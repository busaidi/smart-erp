use laravel::crypt;
use laravel::db::{self, Transaction};
use serde_json::json;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx, "ALTER TABLE users ADD COLUMN two_factor text")
        .statement()
        .await?;
    db::query!(
        tx,
        "LOCK TABLE authenticators, recovery_tokens IN ACCESS EXCLUSIVE MODE"
    )
    .statement()
    .await?;
    let rows = db::query!(tx, "SELECT user_id,secret,last_step FROM authenticators")
        .select_as::<(u64, String, i64)>()
        .await?;
    for (id, encrypted, last_step) in rows {
        // Import the 20-byte authenticator key and replay counter into the 0.6 encrypted
        // credentials format. Hashed recovery codes cannot be imported as usable codes.
        let raw = crypt::decrypt_string(&encrypted)?;
        let secret = base32::decode(base32::Alphabet::Rfc4648 { padding: false }, &raw)
            .filter(|bytes| raw.len() == 32 && bytes.len() == 20)
            .ok_or_else(|| std::io::Error::other("Invalid authenticator key, aborting migration"))?;
        let credentials = crypt::encrypt_string(
            &json!({
                "secret":secret, "last_step":last_step, "recovery_codes":[], "enabled_at":laravel::now()
            })
            .to_string(),
        )?;
        if db::query!(tx, "UPDATE users SET two_factor={credentials} WHERE id={id}")
            .update()
            .await?
            != 1
        {
            return Err(std::io::Error::other("Authenticator owner missing").into());
        }
    }
    db::query!(tx, "DROP TABLE recovery_tokens, authenticators")
        .statement()
        .await?;
    Ok(())
}
