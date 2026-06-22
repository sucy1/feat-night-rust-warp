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
/// # Example
///
/// ```
/// use warp::Filter;
///
/// // Handlers
/// async fn list_users() -> &'static str {
///     "users list"
/// }
///
/// async fn get_user(id: u32) -> String {
///     format!("user {}", id)
/// }
///
/// async fn create_user(name: String) -> String {
///     format!("created: {}", name)
/// }
///
/// // Middleware examples (replace with real filters)
/// fn auth() -> impl warp::Filter<Extract = (), Error = warp::Rejection> + Copy {
///     warp::any().and_then(|| async { Ok::<(), warp::Rejection>(()) }).untuple_one()
/// }
///
/// fn log() -> impl warp::Filter<Extract = (), Error = std::convert::Infallible> + Copy {
///     warp::any().map(|| ()).untuple_one()
/// }
///
/// let routes = warp::service! {
///     // Global middleware applied to all routes
///     with(log());
///
///     GET "users" => list_users,
///     GET "users" / u32 => get_user,
///     POST "users" => [auth()] => [warp::body::json()] => create_user,
/// };
/// ```
///
/// The equivalent code without the macro would be:
///
/// ```
/// use warp::Filter;
///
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
///         .and(warp::post())
///         .and(warp::body::json())
///         .then(create_user));
/// ```
///
/// [`path!`]: crate::path
#[macro_export]
macro_rules! service {
    ($($tokens:tt)*) => ({
        $crate::__svc!(@main [] [] $($tokens)*)
    });
}

#[doc(hidden)]
#[macro_export]
macro_rules! __svc {
    // ============================================
    // Main entry: parse global middleware first
    // ============================================
    (@main [$($global:expr),*] [] with($($mw:expr),* $(,)?); $($rest:tt)*) => {
        $crate::__svc!(@main [$($global),* $($mw),*] [] $($rest)*)
    };

    // After global middleware, parse routes one by one
    (@main [$($global:expr),*] [] $($rest:tt)*) => {
        $crate::__svc!(@route [$($global),*] [] $($rest)*)
    };

    // ============================================
    // Parse a single route: start with HTTP method or path
    // ============================================

    // HTTP methods
    (@route [$($global:expr),*] [] GET $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::get()] [] $($rest)*)
    };
    (@route [$($global:expr),*] [] POST $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::post()] [] $($rest)*)
    };
    (@route [$($global:expr),*] [] PUT $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::put()] [] $($rest)*)
    };
    (@route [$($global:expr),*] [] DELETE $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::delete()] [] $($rest)*)
    };
    (@route [$($global:expr),*] [] PATCH $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::patch()] [] $($rest)*)
    };
    (@route [$($global:expr),*] [] HEAD $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::head()] [] $($rest)*)
    };
    (@route [$($global:expr),*] [] OPTIONS $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [warp::options()] [] $($rest)*)
    };

    // No HTTP method, start with path
    (@route [$($global:expr),*] [] $first:tt $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [] [$first] $($rest)*)
    };

    // ============================================
    // Parse path: collect tokens until =>
    // ============================================

    // Found =>, now check what comes next: [mw] => handler or just handler
    (@path [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] => $($rest:tt)*) => {
        $crate::__svc!(@after_arrow [$($global),*] [$($method)?] [$($path)*] $($rest)*)
    };

    // Collect path tokens
    (@path [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] $tok:tt $($rest:tt)*) => {
        $crate::__svc!(@path [$($global),*] [$($method)?] [$($path)* $tok] $($rest)*)
    };

    // ============================================
    // After first =>: collect middleware chains and handler
    // Supports: [mw1, mw2] => [mw3] => handler
    // ============================================

    // Entry point: start with empty middleware accumulator
    (@after_arrow [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] $($rest:tt)*) => {
        $crate::__svc!(@collect_mw [$($global),*] [$($method)?] [$($path)*] [] $($rest)*)
    };

    // Recursively collect middleware: [mw1, mw2] => more
    (@collect_mw [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] [$($mw:expr),*]
        [$($new_mw:expr),* $(,)?] => $($rest:tt)*) => {
        $crate::__svc!(@collect_mw [$($global),*] [$($method)?] [$($path)*] [$($mw),* $($new_mw),*] $($rest)*)
    };

    // Found handler, more routes follow (comma + at least one token)
    (@collect_mw [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] [$($mw:expr),*]
        $handler:expr, $first:tt $($rest:tt)*) => {{
        let this = $crate::__svc!(@build_one [$($global),*] [$($method)?] [$($path)*] [$($mw),*] $handler);
        let rest = $crate::__svc!(@main [$($global),*] [] $first $($rest)*);
        $crate::Filter::or(this, rest)
    }};

    // Found handler, last route (trailing comma)
    (@collect_mw [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] [$($mw:expr),*]
        $handler:expr,) => {
        $crate::__svc!(@build_one [$($global),*] [$($method)?] [$($path)*] [$($mw),*] $handler)
    };

    // Found handler, last route (no comma)
    (@collect_mw [$($global:expr),*] [$($method:expr)?] [$($path:tt)*] [$($mw:expr),*]
        $handler:expr) => {
        $crate::__svc!(@build_one [$($global),*] [$($method)?] [$($path)*] [$($mw),*] $handler)
    };

    // ============================================
    // Build a single route
    // ============================================
    // The handler is attached with .then() so it receives all extracted values
    // (path_params, global_values, route_values, method)

    // With global middleware, method, path, route middleware
    (@build_one [$($g:expr),+] [$($m:expr)?] [$($p:tt)*] [$($r:expr),+] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($g))*
            $(.and($r))*
            $(.and($m))?
            .then($h)
    }};

    // With global middleware, method, path - no route middleware
    (@build_one [$($g:expr),+] [$($m:expr)?] [$($p:tt)*] [] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($g))*
            $(.and($m))?
            .then($h)
    }};

    // With method, path, route middleware - no global
    (@build_one [] [$($m:expr)?] [$($p:tt)*] [$($r:expr),+] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($r))*
            $(.and($m))?
            .then($h)
    }};

    // With method, path - no global, no route middleware
    (@build_one [] [$($m:expr)?] [$($p:tt)*] [] $h:expr) => {{
        $crate::path!($($p)*)
            $(.and($m))?
            .then($h)
    }};
}
