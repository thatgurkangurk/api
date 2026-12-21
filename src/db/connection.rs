use super::models::User;
use super::session_store::{SessionRow, ToastySessionStore};
use crate::error::{Context, Report, Result};

pub struct Database {
    pub db: toasty::Db,
    pub session_store: ToastySessionStore,
}

impl Database {
    pub async fn connect(database_url: &str) -> Result<Self> {
        let db = toasty::Db::builder()
            .models(toasty::models!(
                SessionRow,
                User,
                crate::db::models::ttcore::video::Video,
                crate::db::models::ttcore::profile::Profile,
                crate::db::models::ttcore::clip::Clip,
            ))
            .pool_pre_ping(true)
            .connect(database_url)
            .await
            .map_err(Report::from)
            .context("failed to connect Toasty to PostgreSQL")?;

        let session_store = ToastySessionStore::new(db.clone());

        Ok(Self { db, session_store })
    }
}
