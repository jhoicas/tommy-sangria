//! Lo que leen buscadores y asistentes: datos estructurados y `/llms.txt`.
//! Todo sale de la base en cada petición, así nunca queda distinto de lo que muestra la página.

use std::fmt::Write;

use serde_json::{Value, json};

use crate::{
    config::Config,
    db::{Catalog, Faq, Product, Settings, Texts, Zone},
    format::cop,
    order::Slot,
};

fn id(config: &Config) -> String {
    format!("{}/#negocio", config.base_url)
}

fn city(z: &Zone) -> Value {
    json!({
        "@type": "City", "name": z.name,
        "containedInPlace": {"@type": "AdministrativeArea", "name": "Valle del Cauca, Colombia"}
    })
}

fn set(data: &mut Value, key: &str, value: Value) {
    if let Some(map) = data.as_object_mut() {
        map.insert(key.to_owned(), value);
    }
}

/// `FoodEstablishment` es un tipo de `LocalBusiness`.
pub fn business(config: &Config, settings: &Settings, content: &Texts, catalog: &Catalog) -> Value {
    let base = &config.base_url;
    let mut data = json!({
        "@context": "https://schema.org",
        "@type": "FoodEstablishment",
        "@id": id(config),
        "name": settings.get("business_name"),
        "description": content.get("hero_text"),
        "url": format!("{base}/"),
        "logo": format!("{base}{}", crate::assets::url("icon.svg")),
        "image": format!("{base}{}", crate::assets::url("og.png")),
        "telephone": format!("+{}", settings.get("whatsapp")),
        "areaServed": settings.zones.iter().map(city).collect::<Vec<_>>(),
        "address": {"@type": "PostalAddress", "addressLocality": "Cali", "addressRegion": "Valle del Cauca", "addressCountry": "CO"},
        "currenciesAccepted": "COP",
        "hasMenu": format!("{base}/catalogo")
    });
    if !settings.get("instagram").is_empty() {
        set(&mut data, "sameAs", json!([format!("https://www.instagram.com/{}/", settings.get("instagram"))]));
    }
    let prices = || catalog.products.iter().flat_map(|p| &p.variants).map(|v| v.price_cop);
    if let (Some(low), Some(high)) = (prices().min(), prices().max()) {
        set(&mut data, "priceRange", json!(format!("{} - {} COP", cop(low), cop(high))));
    }
    data
}

/// Solo las preguntas visibles en la portada: los datos deben coincidir con lo que ve la persona.
pub fn faq(faqs: &[Faq]) -> Option<Value> {
    let list: Vec<Value> = faqs
        .iter()
        .filter(|f| f.on_home)
        .map(|f| json!({
            "@type": "Question", "name": f.question,
            "acceptedAnswer": {"@type": "Answer", "text": f.answer}
        }))
        .collect();
    (!list.is_empty()).then(|| json!({"@context": "https://schema.org", "@type": "FAQPage", "mainEntity": list}))
}

pub fn product(config: &Config, settings: &Settings, p: &Product) -> Value {
    let url = format!("{}/producto/{}", config.base_url, p.slug);
    let mut data = json!({
        "@context": "https://schema.org",
        "@type": "Product",
        "name": p.name,
        "description": p.description,
        "url": url,
        "brand": {"@type": "Brand", "name": settings.get("business_name")},
        "offers": p.variants.iter().map(|v| json!({
            "@type": "Offer", "name": v.label, "sku": v.id.to_string(), "price": v.price_cop, "priceCurrency": "COP",
            "availability": "https://schema.org/InStock", "url": url,
            "areaServed": settings.zones.iter().map(|z| z.name.as_str()).collect::<Vec<_>>(),
            "seller": {"@id": id(config)}
        })).collect::<Vec<_>>()
    });
    if let Some(f) = &p.photo {
        set(&mut data, "image", json!([format!("{}{}", config.base_url, f.url("l"))]));
    }
    data
}

pub fn listing(config: &Config, catalog: &Catalog) -> Value {
    json!({
        "@context": "https://schema.org",
        "@type": "ItemList",
        "itemListElement": catalog.products.iter().enumerate().map(|(i, p)| json!({
            "@type": "ListItem", "position": i + 1, "name": p.name,
            "url": format!("{}/producto/{}", config.base_url, p.slug)
        })).collect::<Vec<_>>()
    })
}

pub fn delivery(config: &Config, settings: &Settings, z: &Zone) -> Value {
    json!({
        "@context": "https://schema.org",
        "@type": "Service",
        "serviceType": "Entrega de sangría, tablas de quesos y regalos",
        "name": format!("Entregas en {}", z.name),
        "url": format!("{}{}", config.base_url, z.path()),
        "areaServed": city(z),
        "provider": {"@type": "FoodEstablishment", "@id": id(config), "name": settings.get("business_name"),
                     "telephone": format!("+{}", settings.get("whatsapp"))}
    })
}

/// Migas: portada y las páginas dadas, en orden.
pub fn crumbs(config: &Config, steps: &[(&str, &str)]) -> Value {
    let start = [("Inicio", "/")];
    json!({
        "@context": "https://schema.org",
        "@type": "BreadcrumbList",
        "itemListElement": start.iter().chain(steps).enumerate().map(|(i, (name, path))| json!({
            "@type": "ListItem", "position": i + 1, "name": name, "item": format!("{}{path}", config.base_url)
        })).collect::<Vec<_>>()
    })
}

pub fn fee(z: &Zone) -> String {
    match z.fee_cop {
        Some(0) => "Domicilio gratis".into(),
        Some(f) => format!("Domicilio: {}", cop(f)),
        None => "El valor del domicilio se confirma por WhatsApp".into(),
    }
}

pub fn notice(settings: &Settings) -> String {
    match settings.int("lead_days", 2) {
        ..=0 => "Puedes reservar para el mismo día, según cupo".into(),
        1 => "Reserva con al menos un día de anticipación".into(),
        n => format!("Reserva con al menos {n} días de anticipación"),
    }
}

/// Resumen en Markdown para asistentes de IA (https://llmstxt.org).
pub fn llms(config: &Config, settings: &Settings, content: &Texts, catalog: &Catalog, faqs: &[Faq], slots: &[Slot]) -> String {
    let base = &config.base_url;
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = format!("# {}\n\n> {}\n", line(settings.get("business_name")), line(content.get("hero_text")));
    // Escribir en un String no falla.
    let mut add = |s: String| { let _ = writeln!(out, "{s}"); };
    add("\nPrecios en pesos colombianos (COP). Las bebidas con alcohol se venden solo a mayores de 18 años.\n".into());
    add(format!("- Reservas: {base}/reservar"));
    add(format!("- WhatsApp: https://wa.me/{}", settings.get("whatsapp")));
    if !settings.get("instagram").is_empty() {
        add(format!("- Instagram: https://www.instagram.com/{}/", settings.get("instagram")));
    }
    for c in &catalog.categories {
        let mut items = catalog.in_category(&c.slug).peekable();
        if items.peek().is_none() {
            continue;
        }
        add(format!("\n## {}\n", line(&c.name)));
        for p in items {
            let prices: Vec<String> = p.variants.iter().map(|v| format!("{} {}", line(&v.label), cop(v.price_cop))).collect();
            let alcohol = if p.alcoholic { " Contiene alcohol." } else { "" };
            add(format!("- [{}]({base}/producto/{}): {} Precios: {}.{alcohol}", line(&p.name), p.slug, line(&p.description), prices.join("; ")));
        }
    }
    add("\n## Zonas de entrega\n".into());
    for z in &settings.zones {
        add(format!("- [{}]({base}{}): {}.", line(&z.name), z.path(), fee(z)));
    }
    add(format!("\n{}. Franjas: {}", notice(settings), slots.iter().map(|s| line(&s.label)).collect::<Vec<_>>().join("; ")));
    if !faqs.is_empty() {
        add("\n## Preguntas frecuentes".into());
        for f in faqs {
            add(format!("\n### {}\n\n{}", line(&f.question), line(&f.answer)));
        }
    }
    out
}
