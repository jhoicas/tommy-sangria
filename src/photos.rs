//! Fotos subidas desde el panel. Nunca se guarda ni se sirve el archivo original:
//! se decodifica, se reduce y se vuelve a codificar, lo que elimina metadatos (ubicación incluida).

use std::io::Cursor;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use image::{codecs::jpeg::JpegEncoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, imageops::FilterType};

use crate::{
    cache::matches,
    error::AppError,
    security::{is_token, random_token},
    state::AppState,
};

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_SIDE: u32 = 10_000;
const MAX_PIXELS: u64 = 40_000_000;

pub struct Photo {
    pub width: u32,
    pub height: u32,
    pub small: Vec<u8>,
    pub large: Vec<u8>,
    /// JPG horizontal: WhatsApp y otras redes no siempre muestran WebP en la vista previa.
    pub share: Vec<u8>,
}

pub fn process(bytes: &[u8]) -> Result<Photo, &'static str> {
    const BROKEN: &str = "No pudimos leer la imagen. Prueba con otra foto.";
    if bytes.len() > MAX_BYTES {
        return Err("La foto pesa más de 10 MB. Usa una más liviana.");
    }
    // El formato sale de los primeros bytes del archivo, no del nombre ni de lo que diga el navegador.
    let format = image::guess_format(bytes)
        .ok()
        .filter(|f| matches!(f, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP))
        .ok_or("Ese archivo no es una foto JPG, PNG o WebP.")?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(200 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| BROKEN)?;
    let (w, h) = decoder.dimensions();
    if w < 200 || h < 200 {
        return Err("La foto es muy pequeña. Usa una de al menos 200 x 200 píxeles.");
    }
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err("La foto tiene demasiados píxeles. Usa una de hasta 40 megapíxeles.");
    }
    let orientation = decoder.orientation().map_err(|_| BROKEN)?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| BROKEN)?;
    img.apply_orientation(orientation);

    let fit = |img: &DynamicImage, side: u32| {
        if img.width().max(img.height()) > side {
            img.resize(side, side, FilterType::Triangle)
        } else {
            img.clone()
        }
    };
    let encode = |img: &DynamicImage| -> Result<Vec<u8>, &'static str> {
        let rgba;
        let encoder = if img.color().has_alpha() {
            rgba = DynamicImage::ImageRgba8(img.to_rgba8());
            webp::Encoder::from_image(&rgba)
        } else {
            rgba = DynamicImage::ImageRgb8(img.to_rgb8());
            webp::Encoder::from_image(&rgba)
        }
        .map_err(|_| BROKEN)?;
        Ok(encoder.encode(80.0).to_vec())
    };
    let large = fit(&img, 1280);
    let small = fit(&large, 560);
    let mut share = Cursor::new(Vec::new());
    let cover = large.resize_to_fill(1200, 630, FilterType::Triangle).to_rgb8();
    JpegEncoder::new_with_quality(&mut share, 82).encode_image(&cover).map_err(|_| BROKEN)?;
    Ok(Photo { width: large.width(), height: large.height(), small: encode(&small)?, large: encode(&large)?, share: share.into_inner() })
}

/// Guarda la foto, la asigna al producto y borra la anterior.
pub async fn save(
    app: &AppState,
    product_id: i64,
    bytes: Vec<u8>,
) -> Result<Result<(), &'static str>, AppError> {
    let _turn = app.heavy.acquire().await.map_err(|e| AppError::Internal(e.to_string()))?;
    let photo = match tokio::task::spawn_blocking(move || process(&bytes))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
    {
        Ok(p) => p,
        Err(m) => return Ok(Err(m)),
    };
    let (id, w, h) = (random_token()?, i64::from(photo.width), i64::from(photo.height));
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let old = sqlx::query_scalar!("SELECT image_id FROM products WHERE id = ?", product_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    sqlx::query!(
        "INSERT INTO images (id, width, height, small, large, share) VALUES (?, ?, ?, ?, ?, ?)",
        id, w, h, photo.small, photo.large, photo.share
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("UPDATE products SET image_id = ? WHERE id = ?", id, product_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM images WHERE id = ?", old).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Ok(()))
}

pub async fn remove(app: &AppState, product_id: i64) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM images WHERE id = (SELECT image_id FROM products WHERE id = ?)",
        product_id
    )
    .execute(&app.db)
    .await?;
    Ok(())
}

pub async fn serve(
    State(app): State<AppState>,
    Path((id, size)): Path<(String, String)>,
    request: HeaderMap,
) -> Result<Response, AppError> {
    if !is_token(&id) {
        return Err(AppError::NotFound);
    }
    // El identificador cambia con cada foto: la dirección siempre apunta al mismo contenido,
    // y una revalidación se responde sin tocar la base.
    let etag = format!("\"{id}-{size}\"");
    let common = [(header::CACHE_CONTROL, "public, max-age=31536000, immutable".to_owned()), (header::ETAG, etag.clone())];
    if matches(&request, &etag) {
        return Ok((StatusCode::NOT_MODIFIED, common).into_response());
    }
    let body = match size.as_str() {
        "s" => sqlx::query_scalar!("SELECT small FROM images WHERE id = ?", id).fetch_optional(&app.db).await?,
        "l" => sqlx::query_scalar!("SELECT large FROM images WHERE id = ?", id).fetch_optional(&app.db).await?,
        "compartir.jpg" => {
            sqlx::query_scalar!("SELECT share FROM images WHERE id = ?", id).fetch_optional(&app.db).await?.flatten()
        }
        _ => None,
    }
    .ok_or(AppError::NotFound)?;
    let mime = if size.ends_with(".jpg") { "image/jpeg" } else { "image/webp" };
    Ok((common, [(header::CONTENT_TYPE, mime)], body).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(w, h).write_to(&mut out, ImageFormat::Jpeg).unwrap();
        out.into_inner()
    }

    #[test]
    fn photos_are_reencoded_and_reduced() {
        let p = process(&jpeg(2400, 1200)).unwrap();
        assert_eq!((p.width, p.height), (1280, 640));
        let cover = image::load_from_memory(&p.share).unwrap();
        assert_eq!((cover.width(), cover.height()), (1200, 630));
        for b in [&p.small, &p.large] {
            assert_eq!(image::guess_format(b).unwrap(), ImageFormat::WebP);
        }
    }

    #[test]
    fn exif_rotation_is_applied_and_metadata_dropped() {
        // Bloque EXIF mínimo con orientación 6 (girar 90°) y una marca que no debe sobrevivir.
        let mut exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
        exif.extend(b"GPS-SECRETO");
        let src = jpeg(800, 400);
        let mut file = src[..2].to_vec();
        file.extend([0xFF, 0xE1]);
        file.extend(u16::try_from(exif.len() + 2).unwrap().to_be_bytes());
        file.extend(&exif);
        file.extend(&src[2..]);
        let p = process(&file).unwrap();
        assert_eq!((p.width, p.height), (400, 800));
        assert!(!p.large.windows(11).any(|w| w == b"GPS-SECRETO"));
    }

    #[test]
    fn dangerous_or_broken_files_are_rejected() {
        let mut truncated = jpeg(600, 600);
        truncated.truncate(60);
        // PNG que declara 60000 x 60000 píxeles en pocos bytes.
        let mut bomb = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(300, 300).write_to(&mut bomb, ImageFormat::Png).unwrap();
        let mut bomb = bomb.into_inner();
        bomb[16..24].copy_from_slice(&[0, 0, 0xEA, 0x60, 0, 0, 0xEA, 0x60]);
        for bad in [
            b"<svg xmlns='http://www.w3.org/2000/svg' onload='alert(1)'/>".to_vec(),
            b"GIF89a....".to_vec(),
            b"<?php system('id');".to_vec(),
            Vec::new(),
            truncated,
            bomb,
            jpeg(50, 50),
            vec![0xFF; MAX_BYTES + 1],
        ] {
            assert!(process(&bad).is_err());
        }
    }
}
