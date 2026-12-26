use super::*;

pub async fn index() -> laravel::Result<Page> {
    let rows = db::query!(
        "SELECT row_to_json(x)::text FROM (SELECT p.id,p.name,p.cost_center,p.budget::text,
         (p.budget-COALESCE(sum(t.estimate),0))::text AS remaining,
         COALESCE(json_agg(json_build_object('id',t.id,'title',t.title,'estimate',t.estimate::text,'done',t.done)
         ORDER BY t.id) FILTER(WHERE t.id IS NOT NULL),'[]') AS tasks
         FROM projects p LEFT JOIN project_tasks t ON t.project_id=p.id GROUP BY p.id ORDER BY p.id DESC) x"
    )
    .select_as::<String>()
    .await?;
    page("projects", rows).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct Project {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, max_length(80))]
    cost_center: String,
    #[validate(required, decimal(0, 3), min_value(0), max_value(999999999999.999))]
    budget: Decimal,
}
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Project>,
) -> laravel::Result<Redirect> {
    let Project {
        name,
        cost_center,
        budget,
    } = form;
    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO projects(name,cost_center,budget) VALUES({name},{cost_center},{budget}) RETURNING id"
        )
        .scalar::<u64>()
        .await?;
        audit(actor.id, "projects", "created", id).await
    })
    .await?;
    saved("/projects")
}

#[laravel::input]
#[validate(authenticated)]
pub struct Task {
    #[validate(required)]
    id: u64,
    #[validate(max_length(120))]
    title: Option<String>,
    #[validate(decimal(0, 3), min_value(0), max_value(999999999999.999))]
    estimate: Option<Decimal>,
    task_id: Option<u64>,
}

pub async fn update(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Task>) -> laravel::Result<Redirect> {
    let Task {
        id,
        title,
        estimate,
        task_id,
    } = form;
    db::transaction(async |_| {
        let (action, changed) = match (title, estimate, task_id) {
            (Some(title), Some(estimate), None) if !title.trim().is_empty() => {
                ("task_added", db::query!(
                    "INSERT INTO project_tasks(project_id,title,estimate)
                     SELECT id,{title},{estimate} FROM projects WHERE id={id} ON CONFLICT DO NOTHING RETURNING project_id"
                ).scalar::<u64>().await?)
            }
            (None, None, Some(task)) => ("task_completed", db::query!(
                "UPDATE project_tasks SET done=true WHERE id={task} AND project_id={id} AND NOT done RETURNING project_id"
            ).scalar::<u64>().await?),
            _ => invalid!(status=>lang::get!("Check the submitted details.")),
        };
        audit(actor.id, "projects", action, changed).await
    })
    .await?;
    saved("/projects")
}
