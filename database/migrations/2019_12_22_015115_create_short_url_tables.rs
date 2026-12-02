//! The tables of `ashallendesign/short-url` 8.x, for a new install or for tests. When a PHP
//! application already owns them, leave the `migrations` feature off so this never runs against
//! its database.

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("short_urls", |table| {
            table.id();
            table.text("destination_url");
            table.string("url_key").unique();
            table.string("default_short_url");
            table.boolean("single_use");
            table.boolean("forward_query_params").default(false);
            table.boolean("track_visits");
            table.integer("redirect_status_code").default(301);
            table.boolean("track_ip_address").default(false);
            table.boolean("track_operating_system").default(false);
            table.boolean("track_operating_system_version").default(false);
            table.boolean("track_browser").default(false);
            table.boolean("track_browser_version").default(false);
            table.boolean("track_referer_url").default(false);
            table.boolean("track_device_type").default(false);
            table.timestamp("activated_at").precision(0).nullable();
            table.timestamp("deactivated_at").precision(0).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    tx.schema()
        .create("short_url_visits", |table| {
            table.id();
            table.foreign_id("short_url_id").constrained();
            table.string("ip_address").nullable();
            table.string("operating_system").nullable();
            table.string("operating_system_version").nullable();
            table.string("browser").nullable();
            table.string("browser_version").nullable();
            table.timestamp("visited_at").precision(0);
            table.text("referer_url").nullable();
            table.string("device_type").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await
}
