use crate::error::AppError;
use refinery::Report;
use rusqlite::Connection;

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

pub fn run_migrations(conn: &mut Connection) -> Result<Report, AppError> {
    let report = embedded::migrations::runner().run(conn)?;
    Ok(report)
}
