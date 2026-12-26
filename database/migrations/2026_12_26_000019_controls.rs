use laravel::db::{self,Transaction};
pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()>{
    db::query!(tx,"CREATE TABLE authenticators(user_id bigint PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,secret text NOT NULL,last_step bigint NOT NULL)").statement().await?;
    db::query!(tx,"CREATE TABLE recovery_tokens(user_id bigint REFERENCES authenticators(user_id) ON DELETE CASCADE,digest text PRIMARY KEY)").statement().await?;
    db::query!(tx,"CREATE TABLE warehouse_access(user_id bigint REFERENCES users(id) ON DELETE CASCADE,warehouse_id bigint REFERENCES warehouses(id),PRIMARY KEY(user_id,warehouse_id))").statement().await?;
    db::query!(tx,"CREATE TABLE approval_limits(kind text PRIMARY KEY,threshold numeric(15,3) NOT NULL CHECK(threshold>=0))").statement().await?;
    db::query!(tx,"CREATE TABLE document_authors(kind text NOT NULL,document_id bigint NOT NULL,actor_id bigint NOT NULL REFERENCES users(id),PRIMARY KEY(kind,document_id))").statement().await?;
    Ok(())
}
