use async_trait::async_trait;
use sqlx::{PgPool, types::Json};

use crate::{
    application::ports::{
        repo_error::RepoError,
        style_photo_catalog_repository::{
            LocalizedText, ResolvedPhotoTags, StyleCollection, StylePhoto,
            StylePhotoCatalogRepository,
        },
    },
};

pub struct PostgresStylePhotoCatalogRepository {
    pool: PgPool,
}

impl PostgresStylePhotoCatalogRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl StylePhotoCatalogRepository for PostgresStylePhotoCatalogRepository {
    #[tracing::instrument(level = "debug", skip_all)]
    async fn list_active_collections(&self) -> Result<Vec<StyleCollection>, RepoError> {
        let rows = sqlx::query_as::<_, CollectionRecord>(
            r#"
            SELECT collection_key, display_name
            FROM haircut_style_collections
            WHERE is_active = TRUE
            ORDER BY sort_order, collection_key
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("style_catalog.list_active_collections"))?;

        Ok(rows
            .into_iter()
            .map(|row| StyleCollection {
                collection_key: row.collection_key,
                display_name: row.display_name.0,
            })
            .collect())
    }

    #[tracing::instrument(level = "debug", skip_all, fields(collection_key = %collection_key))]
    async fn list_active_photos(
        &self,
        collection_key: &str,
    ) -> Result<Option<Vec<StylePhoto>>, RepoError> {
        let active_collection = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM haircut_style_collections
                WHERE collection_key = $1 AND is_active = TRUE
            )
            "#,
        )
        .bind(collection_key)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err("style_catalog.check_collection"))?;

        if !active_collection {
            return Ok(None);
        }

        let rows = sqlx::query_as::<_, PhotoRecord>(
            r#"
            SELECT
                photo.photo_id,
                photo.image_url,
                photo.alt_text,
                COALESCE(
                    array_agg(DISTINCT tag.tag_key ORDER BY tag.tag_key)
                        FILTER (WHERE tag.tag_key IS NOT NULL),
                    ARRAY[]::TEXT[]
                ) AS tag_keys
            FROM haircut_style_photo_collections AS membership
            INNER JOIN haircut_style_photos AS photo
                ON photo.photo_id = membership.photo_id
               AND photo.is_active = TRUE
            INNER JOIN haircut_style_collections AS collection
                ON collection.collection_key = membership.collection_key
               AND collection.is_active = TRUE
            LEFT JOIN haircut_style_photo_tags AS photo_tag
                ON photo_tag.photo_id = photo.photo_id
            LEFT JOIN haircut_style_tags AS tag
                ON tag.tag_key = photo_tag.tag_key
               AND tag.is_active = TRUE
            WHERE membership.collection_key = $1
            GROUP BY
                photo.photo_id,
                photo.image_url,
                photo.alt_text,
                membership.sort_order
            HAVING COUNT(DISTINCT tag.tag_key) > 0
            ORDER BY membership.sort_order, photo.photo_id
            "#,
        )
        .bind(collection_key)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("style_catalog.list_active_photos"))?;

        Ok(Some(
            rows.into_iter()
                .map(|row| StylePhoto {
                    photo_id: row.photo_id,
                    image_url: row.image_url,
                    alt_text: row.alt_text.0,
                    tag_keys: row.tag_keys,
                })
                .collect(),
        ))
    }

    #[tracing::instrument(level = "debug", skip_all, fields(photo_count = photo_ids.len()))]
    async fn resolve_active_photo_tags(
        &self,
        photo_ids: &[String],
    ) -> Result<Vec<ResolvedPhotoTags>, RepoError> {
        if photo_ids.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query_as::<_, PhotoTagsRecord>(
            r#"
            SELECT
                photo.photo_id,
                COALESCE(
                    array_agg(DISTINCT tag.tag_key ORDER BY tag.tag_key)
                        FILTER (WHERE tag.tag_key IS NOT NULL),
                    ARRAY[]::TEXT[]
                ) AS tag_keys
            FROM unnest($1::TEXT[]) AS requested(photo_id)
            INNER JOIN haircut_style_photos AS photo
                ON photo.photo_id = requested.photo_id
               AND photo.is_active = TRUE
            LEFT JOIN haircut_style_photo_tags AS photo_tag
                ON photo_tag.photo_id = photo.photo_id
            LEFT JOIN haircut_style_tags AS tag
                ON tag.tag_key = photo_tag.tag_key
               AND tag.is_active = TRUE
            WHERE EXISTS (
                SELECT 1
                FROM haircut_style_photo_collections AS membership
                INNER JOIN haircut_style_collections AS collection
                    ON collection.collection_key = membership.collection_key
                   AND collection.is_active = TRUE
                WHERE membership.photo_id = photo.photo_id
            )
            GROUP BY photo.photo_id
            HAVING COUNT(DISTINCT tag.tag_key) > 0
            "#,
        )
        .bind(photo_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err("style_catalog.resolve_active_photo_tags"))?;

        Ok(rows
            .into_iter()
            .map(|row| ResolvedPhotoTags {
                photo_id: row.photo_id,
                tag_keys: row.tag_keys,
            })
            .collect())
    }
}

#[derive(sqlx::FromRow)]
struct CollectionRecord {
    collection_key: String,
    display_name: Json<LocalizedText>,
}

#[derive(sqlx::FromRow)]
struct PhotoRecord {
    photo_id: String,
    image_url: String,
    alt_text: Json<LocalizedText>,
    tag_keys: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct PhotoTagsRecord {
    photo_id: String,
    tag_keys: Vec<String>,
}

fn db_err(operation: &'static str) -> impl FnOnce(sqlx::Error) -> RepoError {
    move |error| {
        let unavailable = matches!(
            error,
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_)
        );
        let source = Box::new(error);

        if unavailable {
            RepoError::Unavailable { operation, source }
        } else {
            RepoError::Unexpected { operation, source }
        }
    }
}
