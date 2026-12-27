use crate::models::{Account, JournalEntry, JournalEntryLine};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang, storage};

#[laravel::input(fills = JournalEntry)]
#[validate(authenticated)]
pub struct EntryForm {
    #[fill(skip)]
    revision: Option<i64>,
    #[validate(required, label = "entry date")]
    entry_date: Date,
    #[validate(required, max_length(255))]
    description: String,
    #[validate(max_length(100))]
    reference: Option<String>,
    #[validate(max_length(100), label = "cost center")]
    cost_center: Option<String>,
    #[fill(skip)]
    #[validate(mimes("pdf", "jpg", "png"), max_kilobytes(5120))]
    attachment: Option<UploadedFile>,
    #[fill(skip)]
    #[serde(default)]
    remove_attachment: bool,
    #[fill(skip)]
    #[validate(required, min_items(2), max_items(100))]
    lines: Vec<Line>,
}

#[laravel::input]
pub struct Line {
    #[validate(required, label = "account")]
    account_id: u64,
    #[validate(max_length(255))]
    description: Option<String>,
    #[validate(decimal(0, 3), min_value(0), max_value(999999999999.999))]
    debit: Option<Decimal>,
    #[validate(decimal(0, 3), min_value(0), max_value(999999999999.999))]
    credit: Option<Decimal>,
}

async fn lines(id: u64) -> laravel::Result<Vec<JournalEntryLine>> {
    JournalEntryLine::query()
        .filter(JournalEntryLine::journal_entry_id.eq(id))
        .order_by(JournalEntryLine::id.asc())
        .get()
        .await
}

// A new preparation supersedes the last one. Unapproved reviews expire at Muscat midnight.
async fn pending_opening(id: u64) -> laravel::Result<bool> {
    Ok(db::query!(
        "SELECT EXISTS(SELECT 1 FROM opening_reviews
            WHERE id=(SELECT max(id) FROM opening_reviews) AND journal={id}
            AND approved IS NULL AND cutover=(now() AT TIME ZONE 'Asia/Muscat')::date)"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

async fn page(entry: Option<JournalEntry>, review: bool) -> laravel::Result<Page> {
    let accounts = Account::query()
        .filter(Account::is_group.eq(false))
        .order_by(Account::code.asc())
        .get()
        .await?;
    let lines = match &entry {
        Some(e) => lines(e.id).await?,
        None => vec![],
    };
    let journal = entry.as_ref().map(|e| e.id);
    let source=db::query!("SELECT CASE s.source_kind
        WHEN 'document' THEN CASE l.side WHEN 'sale' THEN '/sales/' ELSE '/purchases/' END||l.order_id||'#doc-'||d.id
        WHEN 'movement' THEN '/inventory/'||m.inventory_item_id||'#movement-'||m.id
        WHEN 'voucher' THEN '/accounting/treasury#voucher-'||s.source_id
        WHEN 'payroll' THEN '/employees/payroll#run-'||s.source_id
        ELSE '/accounting/entries/'||s.source_id END
        FROM journal_sources s LEFT JOIN trade_documents d ON s.source_kind='document' AND s.source_id=d.id
        LEFT JOIN trade_lines l ON l.id=coalesce(d.sale_id,d.purchase_id) AND l.side=CASE WHEN d.sale_id IS NULL THEN 'purchase' ELSE 'sale' END
        LEFT JOIN inventory_movements m ON s.source_kind='movement' AND s.source_id=m.id
        WHERE s.journal_id={journal}").scalar::<String>().await?;
    let opening_pending = match &entry {
        Some(e) if e.status == "draft" && source.is_none() => pending_opening(e.id).await?,
        _ => false,
    };
    let review = review || source.is_some();
    Ok(inertia::render(
        "Apps/Accounting/EntryForm",
        props! {entry,accounts,lines,review,source,opening_pending},
    ))
}

pub async fn create() -> laravel::Result<Page> {
    page(None, false).await
}
pub async fn show(entry: JournalEntry) -> laravel::Result<Page> {
    page(Some(entry), true).await
}
pub async fn edit(entry: JournalEntry) -> laravel::Result<Page> {
    let locked = entry.status != "draft";
    page(Some(entry), locked).await
}

async fn lock_draft(id: u64, posting: bool) -> laravel::Result<JournalEntry> {
    let entry = JournalEntry::query()
        .filter(JournalEntry::id.eq(id))
        .lock_for_update()
        .first_or_fail()
        .await?;
    if entry.status != "draft"
        || !posting
            && db::query!("SELECT journal_id FROM journal_sources WHERE journal_id={id}")
                .scalar::<u64>()
                .await?
                .is_some()
    {
        invalid!(status=>lang::get!("Posted journal entries are locked."));
    }
    Ok(entry)
}

fn check_revision(entry: &JournalEntry, revision: Option<i64>) -> laravel::Result<()> {
    if revision != Some(entry.revision) {
        invalid!(revision => lang::get!("This draft changed. Reload and review it before continuing."));
    }
    Ok(())
}

async fn check(lines: &[Line]) -> laravel::Result<()> {
    let ids: Vec<_> = lines.iter().map(|l| l.account_id).collect();
    let accounts = Account::query()
        .filter(Account::id.is_in(ids))
        .filter(Account::is_group.eq(false))
        .order_by(Account::id.asc())
        .shared_lock()
        .get()
        .await?;
    let zero = Decimal::from(0);
    let mut difference = zero.clone();
    for (i, line) in lines.iter().enumerate() {
        if !accounts.iter().any(|a| a.id == line.account_id) {
            invalid!(format!("lines.{i}.account_id")=>lang::get!("Entries can only be posted to posting accounts."));
        }
        let debit = line.debit.as_ref().unwrap_or(&zero);
        let credit = line.credit.as_ref().unwrap_or(&zero);
        if debit < &zero || credit < &zero || (debit == &zero) == (credit == &zero) {
            invalid!(format!("lines.{i}.debit")=>lang::get!("Enter a positive debit or credit on each line, never both."));
        }
        difference += debit - credit;
    }
    if lines.len() < 2 || difference != zero {
        invalid!(lines=>lang::get!("Total debits must equal total credits across at least two lines."));
    }
    Ok(())
}

pub async fn store(
    laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
    Valid(form): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    save(None, form, actor.id).await
}
pub async fn update(
    laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
    entry: JournalEntry,
    Valid(form): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    save(Some(entry.id), form, actor.id).await
}

async fn save(id: Option<u64>, form: EntryForm, actor: u64) -> laravel::Result<Redirect> {
    let upload = match &form.attachment {
        Some(file) => Some(file.store("journals").disk("local").await?),
        None => None,
    };
    let result = db::transaction(async |_| {
        let mut obsolete = None;
        check(&form.lines).await?;
        let entry = if let Some(id) = id {
            let mut entry = lock_draft(id, false).await?;
            check_revision(&entry, form.revision)?;
            if upload.is_some() || form.remove_attachment {
                obsolete = entry.attachment.clone();
                update!(entry { attachment: &upload }).await?;
            }
            update!(entry { ..&form }).await?;
            update!(entry { revision += 1 }).await?;
            JournalEntryLine::query()
                .filter(JournalEntryLine::journal_entry_id.eq(id))
                .delete()
                .await?;
            entry
        } else {
            create!(JournalEntry {
                attachment: &upload,
                ..&form
            })
            .await?
        };
        for line in &form.lines {
            create!(JournalEntryLine {
                journal_entry_id: entry.id,
                account_id: line.account_id,
                description: &line.description,
                debit: line.debit.clone().unwrap_or_default(),
                credit: line.credit.clone().unwrap_or_default(),
            })
            .await?;
        }
        if id.is_none() {
            super::controls::author("journal", entry.id, actor).await?;
        }
        Ok((entry.id, obsolete))
    })
    .await;
    let cleanup = match &result {
        Ok((_, old)) => old,
        Err(_) => &upload,
    };
    if let Some(path) = cleanup {
        storage::disk("local")?.delete(path).await?;
    }
    let (id, _) = result?;
    Ok(Redirect::to(format!("/accounting/entries/{id}")).with("status", lang::get!("Journal draft saved.")))
}

pub async fn destroy(entry: JournalEntry) -> laravel::Result<Redirect> {
    let path = db::transaction(async |_| {
        let draft = lock_draft(entry.id, false).await?;
        let path = draft.attachment.clone();
        draft.delete().await?;
        Ok(path)
    })
    .await?;
    if let Some(path) = path {
        storage::disk("local")?.delete(&path).await?;
    }
    Ok(Redirect::to("/accounting").with("status", lang::get!("Journal draft deleted.")))
}

pub mod posting {
    use super::*;

    #[laravel::input]
    #[validate(authenticated)]
    pub struct PostDraft {
        #[validate(required)]
        revision: i64,
    }

    pub async fn store(
        laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
        entry: JournalEntry,
        Valid(form): Valid<PostDraft>,
    ) -> laravel::Result<Redirect> {
        let id = entry.id;
        db::transaction(async |_| {
            // Serialize with opening preparation before reading its latest review.
            db::query!("SELECT id FROM company_settings WHERE id=1 FOR SHARE")
                .scalar::<u64>()
                .await?;
            if pending_opening(id).await? {
                invalid!(status=>lang::get!("Approve this opening journal through company settings."));
            }
            post(id, form.revision, actor.id).await
        })
        .await?;
        Ok(Redirect::to(format!("/accounting/entries/{id}")).with("status", lang::get!("Journal entry posted.")))
    }

    pub(crate) async fn post(id: u64, revision: i64, actor: u64) -> laravel::Result<()> {
        let mut draft = lock_draft(id, true).await?;
        let who = actor;
        if db::query!("SELECT journal_id FROM journal_sources WHERE journal_id={id} AND posting_mode='independent' AND actor_id={who}").scalar::<u64>().await?.is_some(){
                invalid!(status=>lang::get!("A different approver is required."));
            }
        check_revision(&draft, Some(revision))?;
        crate::http::handlers::settings::ensure_open(draft.entry_date).await?;
        let rows: Vec<_> = lines(id)
            .await?
            .into_iter()
            .map(|l| Line {
                account_id: l.account_id,
                description: l.description,
                debit: Some(l.debit),
                credit: Some(l.credit),
            })
            .collect();
        check(&rows).await?;
        crate::http::handlers::controls::check("journal", id, actor).await?;
        update!(draft { status: "posted" }).await?;
        crate::models::AccessEvent::record(
            &format!("#{}", actor),
            "journal.posted",
            &format!("journal:{id}"),
            serde_json::json!({"before":"draft","after":"posted","date":draft.entry_date}),
        )
        .await?;
        Ok(())
    }
}

pub mod attachment {
    use super::*;
    pub async fn show(entry: JournalEntry) -> laravel::Result<storage::FileResponse> {
        let path = entry.attachment.as_deref().ok_or_else(|| laravel::abort(404))?;
        let extension = path.rsplit('.').next().unwrap_or("bin");
        Ok(storage::disk("local")?
            .download(path)?
            .name(format!("JV-{:04}.{extension}", entry.id)))
    }
}
