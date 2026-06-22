#![deny(warnings)]

use std::sync::{Arc, Mutex};
use warp::Filter;

fn counter_mw(counter: Arc<Mutex<u32>>) -> impl warp::Filter<Extract = (), Error = std::convert::Infallible> + Clone {
    warp::any()
        .map(move || { let mut c = counter.lock().unwrap(); *c += 1; })
        .untuple_one()
}

fn inject_value<T: Clone + Send + 'static>(value: T) -> impl warp::Filter<Extract = (T,), Error = std::convert::Infallible> + Clone {
    warp::any().map(move || value.clone())
}

fn auth() -> impl warp::Filter<Extract = (), Error = warp::Rejection> + Copy {
    warp::header::optional::<String>("x-auth")
        .and_then(|auth: Option<String>| async move {
            match auth { Some(_) => Ok(()), None => Err(warp::reject::not_found()) }
        })
        .untuple_one()
}

// ---- Basic routing ----

#[tokio::test]
async fn basic_routes() {
    let _ = pretty_env_logger::try_init();
    let routes = warp::service! {
        "a" => || async { "A" },
        "b" => || async { "B" },
    };
    assert_eq!(warp::test::request().path("/a").reply(&routes).await.body(), "A");
    assert_eq!(warp::test::request().path("/b").reply(&routes).await.body(), "B");
    assert_eq!(warp::test::request().path("/c").reply(&routes).await.status(), 404);
}

// ---- Path params ----

#[tokio::test]
async fn path_params() {
    let _ = pretty_env_logger::try_init();
    let routes = warp::service! {
        "users" / u32 => |id: u32| async move { format!("u{}", id) },
        "items" / String / u32 => |n: String, q: u32| async move { format!("{}x{}", n, q) },
    };
    assert_eq!(warp::test::request().path("/users/42").reply(&routes).await.body(), "u42");
    assert_eq!(warp::test::request().path("/items/hat/3").reply(&routes).await.body(), "hatx3");
}

// ---- HTTP methods ----

#[tokio::test]
async fn http_methods() {
    let _ = pretty_env_logger::try_init();
    let routes = warp::service! {
        GET "x" => || async { "G" },
        POST "x" => || async { "P" },
        PUT "x" / u32 => |id: u32| async move { format!("U{}", id) },
        DELETE "x" / u32 => |id: u32| async move { format!("D{}", id) },
    };
    assert_eq!(warp::test::request().method("GET").path("/x").reply(&routes).await.body(), "G");
    assert_eq!(warp::test::request().method("POST").path("/x").reply(&routes).await.body(), "P");
    assert_eq!(warp::test::request().method("PUT").path("/x/7").reply(&routes).await.body(), "U7");
    assert_eq!(warp::test::request().method("DELETE").path("/x/7").reply(&routes).await.body(), "D7");
    assert_eq!(warp::test::request().method("PATCH").path("/x").reply(&routes).await.status(), 405);
}

// ---- Global middleware ----

#[tokio::test]
async fn global_middleware() {
    let _ = pretty_env_logger::try_init();
    let counter = Arc::new(Mutex::new(0));
    let routes = warp::service! {
        with(counter_mw(counter.clone()), inject_value("gl".to_string()));
        "a" => |g: String| async move { format!("a-{}", g) },
        "b" => |g: String| async move { format!("b-{}", g) },
    };
    assert_eq!(warp::test::request().path("/a").reply(&routes).await.body(), "a-gl");
    assert_eq!(warp::test::request().path("/b").reply(&routes).await.body(), "b-gl");
    assert_eq!(*counter.lock().unwrap(), 2);
}

// ---- Per-route middleware ----

#[tokio::test]
async fn per_route_middleware() {
    let _ = pretty_env_logger::try_init();
    let routes = warp::service! {
        "public" => || async { "pub" },
        "private" => [auth()] => || async { "priv" },
        "items" / u32 => [inject_value("rw".to_string())] => |id: u32, role: String| async move {
            format!("{}-{}", role, id)
        },
    };
    assert_eq!(warp::test::request().path("/public").reply(&routes).await.status(), 200);
    assert_eq!(warp::test::request().path("/private").reply(&routes).await.status(), 404);
    assert_eq!(warp::test::request().path("/private").header("x-auth", "t").reply(&routes).await.body(), "priv");
    assert_eq!(warp::test::request().path("/items/5").reply(&routes).await.body(), "rw-5");
}

// ---- Multiple per-route middleware (body handling) ----

#[tokio::test]
async fn per_route_multiple_and_body() {
    let _ = pretty_env_logger::try_init();
    let routes = warp::service! {
        POST "echo" => [
            warp::body::content_length_limit(1024),
            warp::body::bytes(),
        ] => |b: bytes::Bytes| async move { format!("e:{}", String::from_utf8_lossy(&b)) },

        POST "users" / u32 => [auth(), warp::body::json::<String>()] =>
            |id: u32, name: String| async move { format!("u{}:{}", id, name) },
    };
    assert_eq!(
        warp::test::request().method("POST").path("/echo").body("hi").reply(&routes).await.body(),
        "e:hi"
    );
    assert_eq!(
        warp::test::request().method("POST").path("/users/3")
            .header("content-type", "application/json").header("x-auth", "t").body("\"alice\"")
            .reply(&routes).await.body(),
        "u3:alice"
    );
}

// ---- Combined global + per-route value order ----

#[tokio::test]
async fn combined_value_order() {
    let _ = pretty_env_logger::try_init();
    let routes = warp::service! {
        with(inject_value("G".to_string()));
        "x" / u32 => [inject_value(7i32)] => |id: u32, g: String, r: i32| async move {
            format!("{}-{}-{}-{}", id, g, r, id)
        },
    };
    assert_eq!(warp::test::request().path("/x/4").reply(&routes).await.body(), "4-G-7-4");
}

// ---- Prefix composability ----

#[tokio::test]
async fn composable_with_prefix() {
    let _ = pretty_env_logger::try_init();
    let api = warp::path!("api" / "v1" / ..);
    let routes = api.and(warp::service! {
        GET "users" => || async { "users" },
        GET "posts" => || async { "posts" },
    });
    assert_eq!(warp::test::request().path("/api/v1/users").reply(&routes).await.body(), "users");
    assert_eq!(warp::test::request().path("/api/v1/posts").reply(&routes).await.body(), "posts");
}

// ---- Trailing comma support ----

#[tokio::test]
async fn trailing_comma() {
    let _ = pretty_env_logger::try_init();
    let _routes = warp::service! {
        "a" => || async { "a" },
        "b" => || async { "b" },
    };
    let _routes2 = warp::service! {
        "a" => || async { "a" },
        "b" => || async { "b" }
    };
}
