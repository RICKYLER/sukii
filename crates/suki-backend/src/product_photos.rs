//! Vendor product photo gallery: up to `MAX_PRODUCT_PHOTOS` per product, one visible cover.

use crate::{auth::User, *};
use axum::extract::{Multipart, Path, State};
use suki_shared::catalog::{MAX_PHOTO_BYTES, MAX_PRODUCT_PHOTOS, ProductPhoto};

const PREFIX: &str = "/images/vendor/";

#[derive(sqlx::FromRow)]
struct PhotoRow {
    id: String,
    public_url: String,
    alt_text: String,
    caption: String,
    is_cover: bool,
    position: i64,
    captured_at: i64,
}

impl From<PhotoRow> for ProductPhoto {
    fn from(row: PhotoRow) -> Self {
        Self {
            id: row.id,
            url: row.public_url,
            alt_text: row.alt_text,
            caption: row.caption,
            is_cover: row.is_cover,
            position: row.position,
            captured_at: row.captured_at,
        }
    }
}

/// Public: visible photos of one product from an active stall, cover first.
pub async fn list(State(s): State<App>, Path(pid): Path<i64>) -> Result<Json<Vec<ProductPhoto>>> {
    let rows: Vec<PhotoRow> = sqlx::query_as(
        "SELECT pp.id, m.public_url, pp.alt_text, pp.caption, pp.is_cover, \
         CAST(pp.position AS SIGNED) AS position, pp.captured_at \
         FROM product_photos pp \
         JOIN media_objects m ON m.id=pp.media_id \
         JOIN products p ON p.id=pp.product_id \
         JOIN users u ON u.id=p.vendor_id \
         WHERE pp.product_id=? AND pp.status='visible' AND u.status='active' \
         ORDER BY pp.is_cover DESC, pp.position ASC",
    )
    .bind(pid)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// Keep `products.photo_count`, `photos_updated_at`, `image` and `image_url`
/// consistent with the gallery and guarantee a visible cover when any photo exists.
pub(crate) async fn sync(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    product_id: i64,
) -> Result<()> {
    let cover: Option<String> = sqlx::query_scalar(
        "SELECT id FROM product_photos WHERE product_id=? AND is_cover AND status='visible'",
    )
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await?;
    if cover.is_none() {
        let first: Option<String> = sqlx::query_scalar(
            "SELECT id FROM product_photos WHERE product_id=? AND status='visible' ORDER BY position LIMIT 1",
        )
        .bind(product_id)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(first) = first {
            sqlx::query("UPDATE product_photos SET is_cover=TRUE WHERE id=?")
                .bind(first)
                .execute(&mut **tx)
                .await?;
        }
    }
    let (count, latest): (i64, Option<i64>) = sqlx::query_as(
        "SELECT COUNT(*), MAX(captured_at) FROM product_photos WHERE product_id=? AND status='visible'",
    )
    .bind(product_id)
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query("UPDATE products SET photo_count=?, photos_updated_at=? WHERE id=?")
        .bind(count)
        .bind(latest)
        .bind(product_id)
        .execute(&mut **tx)
        .await?;
    let cover: Option<(String, String)> = sqlx::query_as(
        "SELECT m.id, m.public_url FROM product_photos pp JOIN media_objects m ON m.id=pp.media_id \
         WHERE pp.product_id=? AND pp.is_cover AND pp.status='visible'",
    )
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((media_id, url)) = cover {
        sqlx::query("UPDATE products SET image=?, image_url=? WHERE id=?")
            .bind(format!("{PREFIX}{media_id}.jpg"))
            .bind(url)
            .bind(product_id)
            .execute(&mut **tx)
            .await?;
    } else {
        sqlx::query("UPDATE products SET image='', image_url=NULL WHERE id=?")
            .bind(product_id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

async fn free_position(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    product_id: i64,
) -> Result<i64> {
    let used: Vec<i64> = sqlx::query_scalar(
        "SELECT CAST(position AS SIGNED) FROM product_photos WHERE product_id=?",
    )
    .bind(product_id)
    .fetch_all(&mut **tx)
    .await?;
    (0..MAX_PRODUCT_PHOTOS)
        .find(|p| !used.contains(p))
        .ok_or_else(|| ApiError::bad("A product can have at most 5 photos"))
}

/// Used by the legacy single-photo flows (create / edit / replace cover):
/// the new photo replaces the current cover in the gallery.
pub(crate) async fn replace_cover(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    product_id: i64,
    vendor_id: &str,
    media_id: &str,
    alt_text: &str,
) -> Result<()> {
    let old: Option<(String, i64)> = sqlx::query_as(
        "SELECT id, CAST(position AS SIGNED) FROM product_photos WHERE product_id=? AND is_cover",
    )
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await?;
    let position = match old {
        Some((old_id, position)) => {
            sqlx::query("DELETE FROM product_photos WHERE id=?")
                .bind(old_id)
                .execute(&mut **tx)
                .await?;
            position
        }
        None => free_position(tx, product_id).await?,
    };
    let at = now();
    sqlx::query(
        "INSERT INTO product_photos(id,product_id,vendor_id,media_id,position,is_cover,alt_text,caption,status,captured_at,created_at) \
         VALUES (?,?,?,?,?,TRUE,?,'','visible',?,?)",
    )
    .bind(media_id)
    .bind(product_id)
    .bind(vendor_id)
    .bind(media_id)
    .bind(position)
    .bind(alt_text)
    .bind(at)
    .bind(at)
    .execute(&mut **tx)
    .await?;
    sync(tx, product_id).await
}

async fn lock_own_product(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    u: &User,
    pid: i64,
) -> Result<String> {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT vendor_id, name FROM products WHERE id=? FOR UPDATE")
            .bind(pid)
            .fetch_optional(&mut **tx)
            .await?;
    match row {
        Some((owner, name)) if owner == u.id => Ok(name),
        _ => Err(ApiError::forbidden()),
    }
}

pub async fn add(
    State(s): State<App>,
    u: User,
    Path(pid): Path<i64>,
    mut multipart: Multipart,
) -> Result<Json<Created<String>>> {
    u.require(&["vendor"])?;
    s.rate_limits.upload(&u.id)?;
    let owner: Option<String> = sqlx::query_scalar("SELECT vendor_id FROM products WHERE id=?")
        .bind(pid)
        .fetch_optional(&s.db)
        .await?;
    if owner.as_deref() != Some(u.id.as_str()) {
        return Err(ApiError::forbidden());
    }
    let permit = crate::media::UPLOADS.try_acquire().map_err(|_| {
        ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "Photo uploads are busy; retry shortly".into(),
        )
    })?;
    let mut photo = None;
    let mut caption = String::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError(e.status(), "Invalid multipart upload".into()))?
    {
        match field.name() {
            Some("photo") if photo.is_none() => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| ApiError(e.status(), "Invalid photo field".into()))?;
                if bytes.is_empty() || bytes.len() > MAX_PHOTO_BYTES {
                    return Err(ApiError::bad("Photo must be no larger than 5 MiB"));
                }
                photo = Some(bytes);
            }
            Some("caption") => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| ApiError(e.status(), "Invalid caption field".into()))?;
                let raw = String::from_utf8(bytes.to_vec())
                    .map_err(|_| ApiError::bad("Caption must be text"))?;
                caption = text(&raw, 0, 160)?;
            }
            _ => return Err(ApiError::bad("Unexpected or repeated upload field")),
        }
    }
    let bytes = photo.ok_or(ApiError::bad("Select a JPEG, PNG or WebP photo"))?;
    let sanitized = crate::media::sanitize(bytes.to_vec(), permit).await?;

    let mut tx = s.db.begin().await?;
    let name = lock_own_product(&mut tx, &u, pid).await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM product_photos WHERE product_id=?")
        .bind(pid)
        .fetch_one(&mut *tx)
        .await?;
    if count >= MAX_PRODUCT_PHOTOS {
        return Err(ApiError::bad("A product can have at most 5 photos"));
    }
    let position = free_position(&mut tx, pid).await?;
    let object_id = id();
    let key = format!("images/{object_id}.jpg");
    let r2 = s.r2.as_ref().ok_or(ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "Image storage unavailable".into(),
    ))?;
    let public_url = r2.put(&key, sanitized).await?;
    let at = now();
    sqlx::query("INSERT INTO media_objects(id,owner_id,product_id,object_key,public_url,created_at) VALUES (?,?,?,?,?,?)")
        .bind(&object_id).bind(&u.id).bind(pid).bind(&key).bind(&public_url).bind(at)
        .execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO product_photos(id,product_id,vendor_id,media_id,position,is_cover,alt_text,caption,status,captured_at,created_at) \
         VALUES (?,?,?,?,?,FALSE,?,?,'visible',?,?)",
    )
    .bind(&object_id)
    .bind(pid)
    .bind(&u.id)
    .bind(&object_id)
    .bind(position)
    .bind(&name)
    .bind(&caption)
    .bind(at)
    .bind(at)
    .execute(&mut *tx)
    .await?;
    sync(&mut tx, pid).await?;
    audit(
        &mut tx,
        &u.id,
        "product.photo.add",
        &pid.to_string(),
        json!({"photo_id": object_id}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(Created { id: object_id }))
}

pub async fn set_cover(
    State(s): State<App>,
    u: User,
    Path((pid, photo_id)): Path<(i64, String)>,
) -> Result<Json<Acknowledged>> {
    u.require(&["vendor"])?;
    let mut tx = s.db.begin().await?;
    lock_own_product(&mut tx, &u, pid).await?;
    let found: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM product_photos WHERE id=? AND product_id=? AND status='visible'",
    )
    .bind(&photo_id)
    .bind(pid)
    .fetch_one(&mut *tx)
    .await?;
    if found != 1 {
        return Err(ApiError(StatusCode::NOT_FOUND, "Photo not found".into()));
    }
    sqlx::query("UPDATE product_photos SET is_cover=FALSE WHERE product_id=? AND is_cover")
        .bind(pid)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE product_photos SET is_cover=TRUE WHERE id=?")
        .bind(&photo_id)
        .execute(&mut *tx)
        .await?;
    sync(&mut tx, pid).await?;
    audit(
        &mut tx,
        &u.id,
        "product.photo.cover",
        &pid.to_string(),
        json!({"photo_id": photo_id}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(Acknowledged { ok: true }))
}

pub async fn remove(
    State(s): State<App>,
    u: User,
    Path((pid, photo_id)): Path<(i64, String)>,
) -> Result<Json<Acknowledged>> {
    u.require(&["vendor"])?;
    let mut tx = s.db.begin().await?;
    lock_own_product(&mut tx, &u, pid).await?;
    let deleted = sqlx::query("DELETE FROM product_photos WHERE id=? AND product_id=?")
        .bind(&photo_id)
        .bind(pid)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if deleted != 1 {
        return Err(ApiError(StatusCode::NOT_FOUND, "Photo not found".into()));
    }
    sync(&mut tx, pid).await?;
    audit(
        &mut tx,
        &u.id,
        "product.photo.remove",
        &pid.to_string(),
        json!({"photo_id": photo_id}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(Acknowledged { ok: true }))
}
