//! Service macro for declaring routes in a list-like syntax.
//!
//! This module provides the `service!` macro, which allows declaring
//! multiple routes in a declarative way, reducing the need for
//! nested `.and()` and `.or()` calls.

/// Convenient way to declare multiple routes as a service.
///
/// This macro allows you to define multiple routes in a list-like
/// syntax, with support for global middleware, HTTP method filters,
/// per-route middleware chains, and path parameter extraction.
///
/// Path syntax is the same as [`path!`] macro: string literals match
/// exact path segments, and type identifiers match path parameters.
///
/// # Features
///
/// - **HTTP method prefixes**: `GET`, `POST`, `PUT`, `DELETE`, `PATCH`, `HEAD`, `OPTIONS`
/// - **Global middleware**: `with(filter1, filter2, ...);` applied to all routes
/// - **Per-route middleware**: `[filter1, filter2] => handler` for route-specific filters
/// - **Path parameter extraction**: Automatically extracts path parameters to pass to handlers
///
/// # Syntax
///
/// ```text
/// service! {
///     [with(mw1, mw2, ...);]
///
///     [METHOD] path_segments [=> [mw1, mw2, ...]] => handler,
///     ...
/// }
/// ```
///
/// - `METHOD` is one of: `GET`, `POST`, `PUT`, `DELETE`, `PATCH`, `HEAD`, `OPTIONS`
/// - `path_segments` use the same syntax as `path!`: `"literal"` or `Type` for params
/// - Middleware filters are combined with `.and()` in declaration order
/// - Handler receives: `(path_params..., global_values..., route_values...)`
/// - Handler is attached with `.then()`, so it can be an async fn or closure
///
/// # Example
///
/// ```
/// use warp::Filter;
///
/// async fn list_users() -> &'static str { "users list" }
/// async fn get_user(id: u32) -> String { format!("user {}", id) }
/// async fn create_user(name: String) -> String { format!("created: {}", name) }
///
/// fn auth() -> impl warp::Filter<Extract = (), Error = warp::Rejection> + Copy {
///     warp::any().and_then(|| async { Ok::<(), warp::Rejection>(()) }).untuple_one()
/// }
///
/// fn log() -> impl warp::Filter<Extract = (), Error = std::convert::Infallible> + Copy {
///     warp::any().map(|| ()).untuple_one()
/// }
///
/// let routes = warp::service! {
///     with(log());
///
///     GET "users" => list_users,
///     GET "users" / u32 => get_user,
///     POST "users" => [auth(), warp::body::json()] => create_user,
/// };
/// ```
///
/// The equivalent code without the macro:
///
/// ```
/// use warp::Filter;
/// # async fn list_users() -> &'static str { "users list" }
/// # async fn get_user(id: u32) -> String { format!("user {}", id) }
/// # async fn create_user(name: String) -> String { format!("created: {}", name) }
/// # fn auth() -> impl warp::Filter<Extract = (), Error = warp::Rejection> + Copy {
/// #     warp::any().and_then(|| async { Ok::<(), warp::Rejection>(()) }).untuple_one()
/// # }
/// # fn log() -> impl warp::Filter<Extract = (), Error = std::convert::Infallible> + Copy {
/// #     warp::any().map(|| ()).untuple_one()
/// # }
///
/// let routes = warp::path!("users")
///     .and(log())
///     .and(warp::get())
///     .then(list_users)
///     .or(warp::path!("users" / u32)
///         .and(log())
///         .and(warp::get())
///         .then(get_user))
///     .or(warp::path!("users")
///         .and(log())
///         .and(auth())
///         .and(warp::body::json())
///         .and(warp::post())
///         .then(create_user));
/// ```
///
/// [`path!`]: crate::path
#[macro_export]
macro_rules! service {
    ($($tokens:tt)*) => ({
        $crate::__svc!(@main [] $($tokens)*)
    });
}

#[doc(hidden)]
#[macro_export]
macro_rules! __svc {
    // ============================================
    // Global middleware: with(mw1, mw2, ...);
    // ============================================
    (@main [$($global:expr),*] with($($mw:expr),* $(,)?); $($rest:tt)*) => {
        $crate::__svc!(@main [$($global),* $($mw),*] $($rest)*)
    };

    // After global middleware (or none), start parsing routes
    (@main [$($global:expr),*] $($rest:tt)*) => {
        $crate::__svc!(@route [$($global),*] $($rest)*)
    };

    // ============================================
    // HTTP method parsing
    // ============================================
    (@route [$($global:expr),*] GET $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::get()] [] $($rest)*)
    };
    (@route [$($global:expr),*] POST $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::post()] [] $($rest)*)
    };
    (@route [$($global:expr),*] PUT $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::put()] [] $($rest)*)
    };
    (@route [$($global:expr),*] DELETE $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::delete()] [] $($rest)*)
    };
    (@route [$($global:expr),*] PATCH $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::patch()] [] $($rest)*)
    };
    (@route [$($global:expr),*] HEAD $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::head()] [] $($rest)*)
    };
    (@route [$($global:expr),*] OPTIONS $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::options()] [] $($rest)*)
    };

    // No HTTP method - first token is path start
    (@route [$($global:expr),*] $first:tt $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [] [$first] $($rest)*)
    };

    // ============================================
    // Path parsing: collect tokens until =>
    // ============================================

    // Found =>, check what follows: [mw...] => handler, or just handler
    (@path [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] => $($rest:tt)*) => {
        $crate::__svc!(@handler [$($global),*] [$($method)?] [$($path)*] [] $($rest)*)
    };

    // Collect path token
    (@path [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] $tok:tt $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [$($method)?] [$($path)* $tok] $($rest)*)
    };

    // ============================================
    // Handler parsing: [mw1, mw2] => handler, or just handler
    // ============================================

    // Per-route middleware: [mw1, mw2, ...] => handler (has more routes after comma)
    (@handler [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] []
        [$($mw:expr),* $(,)?] => $handler:expr, $first:tt $($rest:tt)*) => {{
        let this = $crate::__svc!(@build [$($global),*] [$($method)?] [$($path)*] [$($mw),*] $handler);
        let rest = $crate::__svc!(@main [$($global),*] $first $($rest)*);
        $crate::Filter::or(this, rest)
    }};

    // Per-route middleware: [mw1, mw2, ...] => handler (trailing comma)
    (@handler [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] []
        [$($mw:expr),* $(,)?] => $handler:expr,) => {
        $crate::__svc!(@build [$($global),*] [$($method)?] [$($path)*] [$($mw),*] $handler)
    };

    // Per-route middleware: [mw1, mw2, ...] => handler (no comma)
    (@handler [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] []
        [$($mw:expr),* $(,)?] => $handler:expr) => {
        $crate::__svc!(@build [$($global),*] [$($method)?] [$($path)*] [$($mw),*] $handler)
    };

    // Direct handler (has more routes after comma)
    (@handler [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] []
        $handler:expr, $first:tt $($rest:tt)*) => {{
        let this = $crate::__svc!(@build [$($global),*] [$($method)?] [$($path)*] [] $handler);
        let rest = $crate::__svc!(@main [$($global),*] $first $($rest)*);
        $crate::Filter::or(this, rest)
    }};

    // Direct handler (trailing comma)
    (@handler [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] []
        $handler:expr,) => {
        $crate::__svc!(@build [$($global),*] [$($method)?] [$($path)*] [] $handler)
    };

    // Direct handler (no comma)
    (@handler [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] []
        $handler:expr) => {
        $crate::__svc!(@build [$($global),*] [$($method)?] [$($path)*] [] $handler)
    };

    // ============================================
    // Build a single route filter chain
    //
    // Order: path.and(global*).and(route*).and(method?).then(handler)
    // Handler receives: (path_params, global_values, route_values)
    // ============================================

    (@build [$($g:expr),+] [$($m:expr)?] [$($p:tt)*] [$($r:expr),+] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($g))*
            $(.and($r))*
            $(.and($m))?
            .then($h)
    }};

    (@build [$($g:expr),+] [$($m:expr)?] [$($p:tt)*] [] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($g))*
            $(.and($m))?
            .then($h)
    }};

    (@build [] [$($m:expr)?] [$($p:tt)*] [$($r:expr),+] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($r))*
            $(.and($m))?
            .then($h)
    }};

    (@build [] [$($m:expr)?] [$($p:tt)*] [] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($m))?
            .then($h)
    }};
}
