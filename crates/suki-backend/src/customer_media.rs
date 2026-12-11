use crate::{auth::User, media, orders, *};
use axum::{
    extract::{Multipart, Path, State},
    http::{StatusCode, header},
};
use serde::Serialize;

const MAX_REQUEST_PHOTOS: usize = 3;
const MAX_ORDER_EVIDENCE: i64 = 5;

#[derive(Serialize)]
pub struct ProductRequest {
    id: String,
    description: String,
    status: String,
    created_at: i64,
    photos: Vec<String>,
}

#[derive(Serialize)]
pub struct Evidence {
    id: String,
    caption: String,
    created_at: i64,
    image: String,
}

fn upload_busy() -> ApiError {
    ApiError(
        StatusCode::TOO_MANY_REQUESTS,
        "Photo uploads are busy; retry shortly".into(),
    )
}

fn private_storage(s: &App) -> Result<&storage::R2> {
    s.r2.as_ref()
        .filter(|r2| r2.has_private_bucket())
        .ok_or(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Private photo storage is not configured".into(),
        ))
}

async fn read_photo(field: axum::extract::multipart::Field<'_>) -> Result<Vec<u8>> {
    let permit = media::UPLOADS.try_acquire().map_err(|_| upload_busy())?;
    let bytes = field
        .bytes()
        .await
        .map_err(|e| ApiError(e.status(), "Invalid photo field".into()))?;
    if bytes.is_empty() || bytes.len() > suki_shared::catalog::MAX_PHOTO_BYTES {
        return Err(ApiError::bad("Photo must be no larger than 5 MiB"));
    }
    media::sanitize_with_profile(bytes.to_vec(), permit, media::PhotoProfile::Evidence).await
}

pub async fn create_product_request(
    State(s): State<App>,
    u: User,
    mut multipart: Multipart,
) -> Result<Json<Value>> {
    u.require(&["customer"])?;
    let storage = private_storage(&s)?;
    let mut description = None;
    let mut photos = Vec::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError(e.status(), "Invalid multipart upload".into()))?
    {
        let field_name = field.name().map(str::to_owned);
        match field_name.as_deref() {
            Some("description") if description.is_none() => {
                let value = field
                    .text()
                    .await
                    .map_err(|e| ApiError(e.status(), "Invalid description field".into()))?;
                description = Some(text(&value, 5, 1000)?);
            }
            Some("photo") if photos.len() < MAX_REQUEST_PHOTOS => {
                photos.push(read_photo(field).await?);
            }
            _ => return Err(ApiError::bad("Unexpected or repeated upload field")),
        }
    }

    if photos.is_empty() {
        return Err(ApiError::bad("Attach at least one reference photo"));
    }
    let description = description.ok_or(ApiError::bad("A product description is required"))?;
    let request_id = id();
    let created_at = now();
    let mut objects = Vec::with_capacity(photos.len());

    for bytes in photos {
        let photo_id = id();
        let key = format!("private/product-requests/{request_id}/{photo_id}.jpg");
        storage.put_private(&key, bytes).await?;
        objects.push((photo_id, key));
    }

    let mut tx = s.db.begin().await?;
    sqlx::query(
        "INSERT INTO customer_product_requests(id,customer_id,description,status,created_at,updated_at) VALUES(?,?,?,'submitted',?,?)",
    )
    .bind(&request_id)
    .bind(&u.id)
    .bind(&description)
    .bind(created_at)
    .bind(created_at)
    .execute(&mut *tx)
    .await?;

    for (photo_id, key) in &objects {
        sqlx::query(
            "INSERT INTO customer_product_request_media(id,request_id,uploader_id,object_key,created_at) VALUES(?,?,?,?,?)",
        )
        .bind(photo_id)
        .bind(&request_id)
        .bind(&u.id)
        .bind(key)
        .bind(created_at)
        .execute(&mut *tx)
        .await?;
    }

    audit(
        &mut tx,
        &u.id,
        "customer.product_request.create",
        &request_id,
        json!({"photo_count": objects.len()}),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({"id": request_id, "status": "submitted"})))
}

pub async fn list_product_requests(
    State(s): State<App>,
    u: User,
) -> Result<Json<Vec<ProductRequest>>> {
    u.require(&["customer", "admin"])?;
    let rows: Vec<(String, String, String, i64)> = if u.role == "admin" {
        sqlx::query_as(
            "SELECT id,description,status,created_at FROM customer_product_requests ORDER BY created_at DESC LIMIT 100",
        )
        .fetch_all(&s.db)
        .await?
    } else {
        sqlx::query_as(
            "SELECT id,description,status,created_at FROM customer_product_requests WHERE customer_id=? ORDER BY created_at DESC LIMIT 100",
        )
        .bind(&u.id)
        .fetch_all(&s.db)
        .await?
    };

    let mut requests = Vec::with_capacity(rows.len());
    for (request_id, description, status, created_at) in rows {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM customer_product_request_media WHERE request_id=? ORDER BY created_at",
        )
        .bind(&request_id)
        .fetch_all(&s.db)
        .await?;
        requests.push(ProductRequest {
            id: request_id.clone(),
            description,
            status,
            created_at,
            photos: ids
                .into_iter()
                .map(|photo| format!("/api/customer/product-requests/{request_id}/photos/{photo}"))
                .collect(),
        });
    }
    Ok(Json(requests))
}

pub async fn product_request_photo(
    State(s): State<App>,
    u: User,
    Path((request_id, photo_id)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    u.require(&["customer", "admin"])?;
    let owner: Option<String> =
        sqlx::query_scalar("SELECT customer_id FROM customer_product_requests WHERE id=?")
            .bind(&request_id)
            .fetch_optional(&s.db)
            .await?;
    if owner.as_deref() != Some(&u.id) && u.role != "admin" {
        return Err(ApiError::forbidden());
    }

    let key: String = sqlx::query_scalar(
        "SELECT object_key FROM customer_product_request_media WHERE id=? AND request_id=?",
    )
    .bind(&photo_id)
    .bind(&request_id)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError(StatusCode::NOT_FOUND, "Photo not found".into()))?;
    let bytes = private_storage(&s)?.get_private(&key).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        bytes,
    ))
}

pub async fn upload_order_evidence(
    State(s): State<App>,
    u: User,
    Path(order_id): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<Value>> {
    u.require(&["customer"])?;
    let order = orders::access(&s, &u, &order_id).await?;
    if order.customer_id != u.id {
        return Err(ApiError::forbidden());
    }
    let storage = private_storage(&s)?;

    let mut caption = String::new();
    let mut caption_seen = false;
    let mut photo = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError(e.status(), "Invalid multipart upload".into()))?
    {
        let field_name = field.name().map(str::to_owned);
        match field_name.as_deref() {
            Some("caption") if !caption_seen => {
                caption_seen = true;
                let value = field
                    .text()
                    .await
                    .map_err(|e| ApiError(e.status(), "Invalid caption field".into()))?;
                caption = text(&value, 0, 500)?;
            }
            Some("photo") if photo.is_none() => photo = Some(read_photo(field).await?),
            _ => return Err(ApiError::bad("Unexpected or repeated upload field")),
        }
    }

    let photo = photo.ok_or(ApiError::bad("Select an order evidence photo"))?;
    let evidence_id = id();
    let key = format!("private/order-evidence/{order_id}/{evidence_id}.jpg");
    let created_at = now();
    let mut tx = s.db.begin().await?;
    sqlx::query("SELECT id FROM orders WHERE id=? FOR UPDATE")
        .bind(&order_id)
        .fetch_one(&mut *tx)
        .await?;
    let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM order_evidence WHERE order_id=?")
        .bind(&order_id)
        .fetch_one(&mut *tx)
        .await?;
    if existing >= MAX_ORDER_EVIDENCE {
        return Err(ApiError::bad(
            "This order already has the maximum of five evidence photos",
        ));
    }

    storage.put_private(&key, photo).await?;
    sqlx::query(
        "INSERT INTO order_evidence(id,order_id,uploader_id,object_key,caption,created_at) VALUES(?,?,?,?,?,?)",
    )
    .bind(&evidence_id)
    .bind(&order_id)
    .bind(&u.id)
    .bind(&key)
    .bind(&caption)
    .bind(created_at)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &u.id,
        "order.evidence.upload",
        &order_id,
        json!({"evidence_id": evidence_id}),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "id": evidence_id,
        "image": format!("/api/orders/{order_id}/evidence/{evidence_id}")
    })))
}

pub async fn list_order_evidence(
    State(s): State<App>,
    u: User,
    Path(order_id): Path<String>,
) -> Result<Json<Vec<Evidence>>> {
    orders::access(&s, &u, &order_id).await?;
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id,caption,created_at FROM order_evidence WHERE order_id=? ORDER BY created_at",
    )
    .bind(&order_id)
    .fetch_all(&s.db)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|(id, caption, created_at)| Evidence {
                image: format!("/api/orders/{order_id}/evidence/{id}"),
                id,
                caption,
                created_at,
            })
            .collect(),
    ))
}

pub async fn order_evidence_photo(
    State(s): State<App>,
    u: User,
    Path((order_id, evidence_id)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    orders::access(&s, &u, &order_id).await?;
    let key: String =
        sqlx::query_scalar("SELECT object_key FROM order_evidence WHERE id=? AND order_id=?")
            .bind(&evidence_id)
            .bind(&order_id)
            .fetch_optional(&s.db)
            .await?
            .ok_or(ApiError(StatusCode::NOT_FOUND, "Photo not found".into()))?;
    let bytes = private_storage(&s)?.get_private(&key).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        bytes,
    ))
}
