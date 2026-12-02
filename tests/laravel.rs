//! The package inside a Laravel for Rust application: the provider's config, the helpers and
//! the response.

use laravel::Application;
use laravel::config::Env;
use laravel::testing::MakesHttpRequests;
use laravel_toon::{Omit, ToToon, ToonConfig, ToonResponse, ToonServiceProvider};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Product {
    id: u64,
    name: String,
    discount: Option<u32>,
}

fn products() -> Vec<Product> {
    vec![
        Product {
            id: 1,
            name: "Lamp".into(),
            discount: None,
        },
        Product {
            id: 2,
            name: "Desk, oak".into(),
            discount: Some(10),
        },
    ]
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_KEY", "01234567890123456789012345678901"),
            ("APP_ENV", "testing"),
            ("SESSION_DRIVER", "memory"),
        ]))
        .with_providers(|providers| {
            providers.add(ToonServiceProvider);
        })
        .with_config(|config, _| {
            let toon = config.section_mut::<ToonConfig>();
            toon.omit = vec![Omit::Null];
            toon.omit_keys = vec!["discount".into()];
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/products", index);
                route.get("/product", show);
                route.get("/broken", broken);
            });
        })
        .create()
}

async fn index() -> ToonResponse<Vec<Product>> {
    ToonResponse(products())
}

async fn broken() -> ToonResponse<std::collections::BTreeMap<(i32, i32), i32>> {
    ToonResponse([((1, 2), 3)].into())
}

async fn show() -> String {
    products().remove(0).to_toon().unwrap()
}

#[laravel::test]
async fn responses_encode_with_the_application_config() {
    let app = app();

    app.get("/products")
        .await
        .assert_status(200)
        .assert_header("content-type", "text/toon; charset=utf-8")
        .assert_see("[2]{id,name}:\n  1,Lamp\n  2,\"Desk, oak\"");

    // The handler's `to_toon` reads the same config: `discount` is an omitted key.
    let response = app.get("/product").await;
    assert_eq!(response.text(), "id: 1\nname: Lamp");

    // A value TOON can't hold, such as a map with tuple keys, is a server error.
    app.get("/broken").await.assert_status(500);
}

#[test]
fn helpers_use_the_defaults_outside_the_application() {
    let toon = products().to_toon().unwrap();

    assert_eq!(
        toon,
        "[2]{id,name,discount}:\n  1,Lamp,null\n  2,\"Desk, oak\",10"
    );
    assert_eq!(
        laravel_toon::decode_as::<Vec<Product>>(&toon).unwrap(),
        products()
    );
}
