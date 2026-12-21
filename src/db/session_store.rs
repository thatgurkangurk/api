use async_trait::async_trait;
use time::OffsetDateTime;
use tower_sessions::{
    session::{self, Record},
    session_store::{self, SessionStore},
};

#[derive(Debug, toasty::Model)]
pub struct SessionRow {
    #[key]
    pub id: String,
    pub data: Vec<u8>,
    pub expiry_unix: i64,
}

#[derive(Debug, Clone)]
pub struct ToastySessionStore {
    pub db: toasty::Db,
}

impl ToastySessionStore {
    pub const fn new(db: toasty::Db) -> Self {
        Self { db }
    }
}

#[async_trait]
impl SessionStore for ToastySessionStore {
    async fn create(&self, record: &mut Record) -> session_store::Result<()> {
        let mut db = self.db.clone();
        let payload =
            serde_json::to_vec(record).map_err(|e| session_store::Error::Encode(e.to_string()))?;

        loop {
            let id_str = record.id.to_string();
            let expiry_unix = record.expiry_date.unix_timestamp();

            let inserted = toasty::create!(SessionRow {
                id: id_str.clone(),
                data: payload.clone(),
                expiry_unix,
            })
            .exec(&mut db)
            .await;

            match inserted {
                Ok(_) => return Ok(()),
                Err(err) => {
                    let rows: Vec<SessionRow> = SessionRow::filter_by_id(&id_str)
                        .exec(&mut db)
                        .await
                        .unwrap_or_default();

                    if !rows.is_empty() {
                        record.id = session::Id::default();
                        continue;
                    }

                    return Err(session_store::Error::Backend(err.to_string()));
                }
            }
        }
    }

    async fn save(&self, record: &Record) -> session_store::Result<()> {
        let mut db = self.db.clone();
        let id_str = record.id.to_string();
        let payload =
            serde_json::to_vec(record).map_err(|e| session_store::Error::Encode(e.to_string()))?;
        let expiry_unix = record.expiry_date.unix_timestamp();

        let mut rows: Vec<SessionRow> = SessionRow::filter_by_id(&id_str)
            .exec(&mut db)
            .await
            .map_err(|e| session_store::Error::Backend(e.to_string()))?;

        match rows.pop() {
            Some(mut row) => {
                toasty::update!(row {
                    data: payload,
                    expiry_unix,
                })
                .exec(&mut db)
                .await
                .map_err(|e| session_store::Error::Backend(e.to_string()))?;
            }
            None => {
                toasty::create!(SessionRow {
                    id: id_str,
                    data: payload,
                    expiry_unix,
                })
                .exec(&mut db)
                .await
                .map_err(|e| session_store::Error::Backend(e.to_string()))?;
            }
        }

        Ok(())
    }

    async fn load(&self, session_id: &session::Id) -> session_store::Result<Option<Record>> {
        let mut db = self.db.clone();
        let id_str = session_id.to_string();

        let mut rows: Vec<SessionRow> = SessionRow::filter_by_id(&id_str)
            .exec(&mut db)
            .await
            .map_err(|e| session_store::Error::Backend(e.to_string()))?;

        let Some(row) = rows.pop() else {
            return Ok(None);
        };

        let now = OffsetDateTime::now_utc().unix_timestamp();
        if row.expiry_unix <= now {
            let _ = row.delete().exec(&mut db).await;
            return Ok(None);
        }

        let record: Record = serde_json::from_slice(&row.data)
            .map_err(|e| session_store::Error::Decode(e.to_string()))?;

        Ok(Some(record))
    }

    async fn delete(&self, session_id: &session::Id) -> session_store::Result<()> {
        let mut db = self.db.clone();
        let id_str = session_id.to_string();

        let mut rows: Vec<SessionRow> = SessionRow::filter_by_id(&id_str)
            .exec(&mut db)
            .await
            .map_err(|e| session_store::Error::Backend(e.to_string()))?;

        if let Some(row) = rows.pop() {
            row.delete()
                .exec(&mut db)
                .await
                .map_err(|e| session_store::Error::Backend(e.to_string()))?;
        }

        Ok(())
    }
}
