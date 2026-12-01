use laravel::http::{Redirect, Request, StatusCode};
use laravel::prelude::*;

use crate::config::ShortUrlConfig;
use crate::events::ShortUrlVisited;
use crate::models::{ShortUrl, ShortUrlVisit};
use crate::resolver::{self, Visitor};
use crate::{client_ip, php_query};

/// `GET /{key}`: stores the visit and redirects to the destination, like PHP's `ShortURLController`.
pub async fn redirect(Params(key): Params<String>, request: Request) -> laravel::Result<Redirect> {
    let Some(link) = ShortUrl::first_where(ShortUrl::url_key.eq(&key)).await? else {
        laravel::abort!(404);
    };

    let now = laravel::now().timestamp();

    let already_visited = link.single_use
        && ShortUrlVisit::query()
            .filter(ShortUrlVisit::short_url_id.eq(link.id))
            .exists()
            .await?;

    if !resolver::allows_access(&link, already_visited, now) {
        laravel::abort!(404);
    }

    let config = laravel::config();
    let visitor = Visitor {
        ip: client_ip::resolve(
            &request,
            config.section::<ShortUrlConfig>().client_ip_from_last_forwarded,
        ),
        user_agent: request.header("user-agent"),
        referer: request.header("referer"),
    };

    let visit = resolver::record_visit(&link, &visitor, now).await?;

    ShortUrlVisited {
        short_url_id: link.id,
        visit_id: visit.id,
    }
    .dispatch()
    .await?;

    let location = if link.forward_query_params {
        php_query::forward(&link.destination_url, request.uri().query())
    } else {
        link.destination_url.clone()
    };

    let status = u16::try_from(link.redirect_status_code)
        .ok()
        .and_then(|code| StatusCode::from_u16(code).ok())
        .filter(StatusCode::is_redirection);

    let Some(status) = status else {
        laravel::abort!(500, "Short URL {} has an invalid redirect status code.", link.id);
    };

    Ok(Redirect::to(location).status(status))
}
