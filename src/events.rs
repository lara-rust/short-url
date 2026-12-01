use laravel::event::Event;

/// Someone opened a short URL and the visit is stored. It's PHP's `ShortURLVisited`: the
/// application decides what to do with it, such as metrics or a webhook.
#[derive(Event)]
pub struct ShortUrlVisited {
    pub short_url_id: i64,
    pub visit_id: i64,
}
