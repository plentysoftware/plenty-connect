//! Every route, matched as the Node server matches them (`src/api.mjs` `handle`): in the order they're added, by
//! pattern, the whole path. A path some route has but not with this method is 405; none at all, 404.

use crate::app::App;
use crate::error::HttpError;
use crate::json;
use crate::people::Person;
use crate::store::Device;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::Arc;

/// Who may call a route (`api.mjs` route kinds).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Anyone.
    Open,
    /// A joined phone, JSON body.
    Phone,
    /// A joined phone, raw body (up to 50 MB).
    PhoneRaw,
    /// A joined phone; the answer is a file sent as it is.
    PhoneOut,
    /// A joined phone, a big body streamed to disk.
    PhoneStream,
    /// The web page (an admin), or an admin's phone.
    Web,
    /// The web page, a big body streamed.
    WebStream,
}

impl Kind {
    fn phone(self) -> bool {
        matches!(
            self,
            Kind::Phone | Kind::PhoneRaw | Kind::PhoneOut | Kind::PhoneStream
        )
    }
    fn streaming(self) -> bool {
        matches!(self, Kind::PhoneStream | Kind::WebStream)
    }
}

/// What a route gives back.
pub enum Answer {
    /// JSON (the usual).
    Json(Value),
    /// A file: its bytes, type and (for a download) name.
    File {
        bytes: Vec<u8>,
        content_type: String,
        name: Option<String>,
    },
    /// A file on disk, streamed as it is (`createReadStream`), with its headers.
    Stream {
        path: std::path::PathBuf,
        len: u64,
        headers: Vec<(&'static str, String)>,
        /// Whether the file goes once it's sent (a file made for this answer).
        remove: bool,
    },
    /// A piece of a file on disk (`206 Partial Content`, for a range request), with its headers.
    Range {
        path: std::path::PathBuf,
        /// Where the piece starts.
        start: u64,
        /// How long it is.
        len: u64,
        /// The whole file's length.
        total: u64,
        headers: Vec<(&'static str, String)>,
    },
    /// 304: the phone already has this version (its If-None-Match is the ETag set on the answer).
    NotModified,
}

/// One request, as a route sees it (`ctx`).
pub struct Ctx {
    /// The server.
    pub app: Arc<App>,
    /// The method.
    pub method: String,
    /// The pattern's groups (`m`).
    pub m: Vec<String>,
    /// The JSON body (`{}` when there's none).
    pub body: Value,
    /// The body as it came (opened, when boxed).
    pub raw: Vec<u8>,
    /// The query.
    pub query: Vec<(String, String)>,
    /// The request's headers (lower-case names).
    pub headers: Vec<(String, String)>,
    /// Headers to put on the answer (`res.setHeader`).
    pub out_headers: Vec<(&'static str, String)>,
    /// Who's asking (`clientIp`).
    pub ip: String,
    /// Whether it's from home (`atHome`).
    pub home: bool,
    /// Whether it came over the encrypted link.
    pub boxed: bool,
    /// PLENTY_REQUIRE_ENCRYPTION.
    pub require_box: bool,
    /// The phone, for phone routes (and an admin's phone on web routes).
    pub dev: Option<Device>,
    /// The signed-in admin, for web routes.
    pub me: Option<Person>,
    /// The web sign-in's token.
    pub token: Option<String>,
    /// A streaming route's body, read as it comes.
    pub stream: Option<crate::stream::BodyIn>,
}

impl Ctx {
    /// A request header (`req.headers[name]`).
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    }

    /// Puts a header on the answer.
    pub fn set_header(&mut self, name: &'static str, value: String) {
        self.out_headers.push((name, value));
    }

    /// A query value (`query.get(name)`): the first, or `None`.
    pub fn q(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// The phone (routes that need one always have one).
    pub fn device(&self) -> Result<&Device, HttpError> {
        self.dev.as_ref().ok_or_else(crate::error::server_error)
    }
}

type Handler = fn(&mut Ctx) -> Result<Answer, HttpError>;

/// A route.
pub struct Route {
    method: &'static str,
    re: Regex,
    kind: Kind,
    /// Only a version 2 signature may use it.
    v2: bool,
    handler: Handler,
}

/// The routes, in the Node server's order.
pub struct Routes(Vec<Route>);

/// The request as the dispatcher needs it.
pub struct Request<'a> {
    /// The method.
    pub method: &'a str,
    /// The path, without the query.
    pub path: &'a str,
    /// The path and query as sent (what a phone signs).
    pub path_and_query: &'a str,
    /// The query, decoded.
    pub query: Vec<(String, String)>,
    /// The headers (lower-case names).
    pub headers: Vec<(String, String)>,
    /// The address the connection came from.
    pub direct: String,
    /// Whether the request was boxed.
    pub boxed: bool,
    /// The X-Plenty-Box header as a phone signs it.
    pub box_header: Option<String>,
}

/// What a phone without the encrypted link is told.
pub const NEED_BOX: &str = "This server only takes encrypted requests. Update the app, or join the server again with a new QR code.";

/// What a phone may use even when its app is turned off (`ALWAYS_OPEN`).
fn always_open(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/api/v1/") else {
        return false;
    };
    [
        "hello",
        "leave",
        "join-codes",
        "two-step",
        "qr",
        "people",
        "move",
        "mine",
        "push",
        "emergency",
    ]
    .iter()
    .any(|w| rest == *w || rest.strip_prefix(w).is_some_and(|r| r.starts_with('/')))
}

impl Routes {
    /// Every route, in the Node server's order.
    pub fn new() -> Routes {
        let mut r = Routes(Vec::new());
        // ---- anyone ----
        r.on("GET", "/api/v1/health", Kind::Open, health);
        r.on("GET", "/api/v1/box", Kind::Open, box_key);
        r.on("GET", "/api/v1/about", Kind::Open, crate::join::about);
        r.on("GET", "/api/v1/apps", Kind::Open, crate::join::apps);
        r.on("POST", "/api/v1/setup", Kind::Open, crate::join::setup);
        r.on("POST", "/api/v1/web/login", Kind::Open, crate::join::login);
        r.on(
            "POST",
            "/api/v1/web/login/wait",
            Kind::Open,
            crate::signin::wait,
        );
        r.on(
            "POST",
            "/api/v1/web/login/cancel",
            Kind::Open,
            crate::signin::cancel,
        );
        r.on("GET", "/api/v1/two-step", Kind::Phone, crate::signin::list);
        r.on(
            "POST",
            "/api/v1/two-step/([A-Za-z0-9_-]{16})",
            Kind::Phone,
            crate::signin::answer,
        );
        r.on("POST", "/api/v1/recover", Kind::Open, crate::join::recover);
        r.on(
            "POST",
            "/api/v1/web/qr",
            Kind::Open,
            crate::signin::qr_start,
        );
        r.on(
            "POST",
            "/api/v1/web/qr/([A-Za-z0-9_-]{12})",
            Kind::Open,
            crate::signin::qr_wait,
        );
        r.on(
            "POST",
            "/api/v1/qr/peek",
            Kind::Phone,
            crate::signin::qr_peek,
        );
        r.on(
            "POST",
            "/api/v1/qr/approve",
            Kind::Phone,
            crate::signin::qr_approve,
        );
        r.on("POST", "/api/v1/join", Kind::Open, crate::join::join);
        r.on(
            "POST",
            "/api/v1/join/preview",
            Kind::Open,
            crate::join::preview,
        );
        // ---- phones ----
        r.on("GET", "/api/v1/hello", Kind::Phone, crate::join::hello);
        r.on("GET", "/api/v1/sync", Kind::Phone, crate::sync::get);
        r.on("POST", "/api/v1/sync", Kind::Phone, crate::sync::post);
        // 0.32.0: the family live channel (a long poll)
        r.on("POST", "/api/v1/live", Kind::Phone, crate::live::poll);
        // 0.34.0: Plenty Find's watching and share-for-a-while links
        r.on(
            "POST",
            "/api/v1/find/watch",
            Kind::Phone,
            crate::find::watch,
        );
        r.on(
            "POST",
            "/api/v1/find/share",
            Kind::Phone,
            crate::find::share,
        );
        r.on(
            "GET",
            "/api/v1/find/s/([A-Za-z0-9_-]{22})",
            Kind::Open,
            crate::find::page,
        );
        r.on("PUT", "/api/v1/files", Kind::PhoneRaw, crate::files::put);
        r.on(
            "GET",
            "/api/v1/files/([A-Za-z0-9_-]{43})",
            Kind::Phone,
            crate::files::get,
        );
        r.on(
            "GET",
            "/api/v1/files/([A-Za-z0-9_-]{43})/info",
            Kind::Phone,
            crate::files::info,
        );
        r.on(
            "POST",
            "/api/v1/uploads",
            Kind::Phone,
            crate::files::upload_start,
        );
        r.on(
            "GET",
            "/api/v1/uploads/(up_[A-Za-z0-9_-]{16})",
            Kind::Phone,
            crate::files::upload_where,
        );
        r.on(
            "PUT",
            "/api/v1/uploads/(up_[A-Za-z0-9_-]{16})",
            Kind::PhoneRaw,
            crate::files::upload_piece,
        );
        r.on(
            "POST",
            "/api/v1/move",
            Kind::Phone,
            crate::files::move_records,
        );
        r.on(
            "POST",
            "/api/v1/join-codes",
            Kind::Phone,
            crate::join::join_codes,
        );
        r.on("POST", "/api/v1/leave", Kind::Phone, crate::join::leave);
        // ---- the web page ----
        r.on(
            "POST",
            "/api/v1/web/logout",
            Kind::Web,
            crate::webpeople::logout,
        );
        r.on(
            "GET",
            "/api/v1/web/overview",
            Kind::Web,
            crate::webpeople::overview,
        );
        r.on(
            "GET",
            "/api/v1/web/apps",
            Kind::Web,
            crate::webpeople::apps_get,
        );
        r.on(
            "PUT",
            "/api/v1/web/apps/([a-z]+)",
            Kind::Web,
            crate::webpeople::apps_put,
        );
        r.on("POST", "/api/v1/web/invite", Kind::Web, crate::join::invite);
        r.on(
            "PUT",
            "/api/v1/web/addresses",
            Kind::Web,
            crate::join::set_addresses,
        );
        r.on(
            "PUT",
            "/api/v1/web/two-step",
            Kind::Web,
            crate::webpeople::two_step,
        );
        r.on(
            "PUT",
            "/api/v1/web/signin-away",
            Kind::Web,
            crate::webpeople::signin_away,
        );
        r.on(
            "PATCH",
            "/api/v1/web/phones/(dev_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::webpeople::phone_rename,
        );
        r.on(
            "DELETE",
            "/api/v1/web/phones/(dev_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::webpeople::phone_remove,
        );
        r.on(
            "POST",
            "/api/v1/web/people",
            Kind::Web,
            crate::webpeople::person_add,
        );
        r.on(
            "GET",
            "/api/v1/web/users",
            Kind::Web,
            crate::webpeople::users,
        );
        r.on(
            "PATCH",
            "/api/v1/web/devices/(dev_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::webpeople::device_rename,
        );
        r.on(
            "DELETE",
            "/api/v1/web/devices/(dev_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::webpeople::device_remove,
        );
        // 0.35.5: deleting data from the web page (from Plenty Connect only, or everywhere)
        r.on(
            "POST",
            "/api/v1/web/delete/preview",
            Kind::Web,
            crate::webdelete::preview,
        );
        r.on(
            "POST",
            "/api/v1/web/delete",
            Kind::Web,
            crate::webdelete::delete,
        );
        r.on(
            "POST",
            "/api/v1/web/items/([a-z]+)",
            Kind::Web,
            crate::webitems::create,
        );
        r.on(
            "GET",
            "/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::webitems::read,
        );
        r.on(
            "PATCH",
            "/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::webitems::update,
        );
        r.on(
            "DELETE",
            "/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::webitems::remove,
        );
        r.on(
            "GET",
            "/api/v1/web/warranty-defaults",
            Kind::Web,
            crate::webitems::warranty_get,
        );
        r.on(
            "PUT",
            "/api/v1/web/warranty-defaults",
            Kind::Web,
            crate::webitems::warranty_put,
        );
        r.on(
            "GET",
            "/api/v1/web/shares",
            Kind::Web,
            crate::webitems::shares,
        );
        r.on(
            "PATCH",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})",
            Kind::Web,
            crate::webpeople::person_edit,
        );
        r.on(
            "DELETE",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})",
            Kind::Web,
            crate::webpeople::person_remove,
        );
        r.on(
            "POST",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/(keep|back|delete-later)",
            Kind::Web,
            crate::webpeople::person_bin,
        );
        r.on(
            "POST",
            "/api/v1/web/passphrase",
            Kind::Web,
            crate::webpeople::passphrase,
        );
        r.on(
            "GET",
            "/api/v1/history/([a-z]+)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Phone,
            crate::weblists::history,
        );
        r.on(
            "PUT",
            "/api/v1/backups",
            Kind::PhoneRaw,
            crate::backups::put,
        );
        r.on("GET", "/api/v1/backups", Kind::Phone, crate::backups::list);
        r.on(
            "POST",
            "/api/v1/backups/file",
            Kind::Phone,
            crate::backups::put_file,
        );
        r.on(
            "GET",
            "/api/v1/backups/(bak_[A-Za-z0-9_-]{12})",
            Kind::Phone,
            crate::backups::get,
        );
        r.on(
            "GET",
            "/api/v1/web/files/([A-Za-z0-9_-]{43})",
            Kind::Web,
            crate::webmisc::file,
        );
        r.on(
            "GET",
            "/api/v1/web/recordings/([A-Za-z0-9_.:-]{1,128})/transcript",
            Kind::Web,
            crate::webmisc::transcript,
        );
        r.on(
            "GET",
            "/api/v1/web/recordings/search",
            Kind::Web,
            crate::webmisc::search,
        );
        r.on(
            "DELETE",
            "/api/v1/web/records/([a-z]+)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::webmisc::record_delete,
        );
        r.on(
            "GET",
            "/api/v1/web/sessions",
            Kind::Web,
            crate::webmisc::sessions,
        );
        r.on(
            "DELETE",
            "/api/v1/web/sessions/([A-Za-z0-9_-]{16})",
            Kind::Web,
            crate::webmisc::session_end,
        );
        r.on(
            "GET",
            "/api/v1/web/backups",
            Kind::Web,
            crate::nightly::web_list,
        );
        r.on(
            "POST",
            "/api/v1/web/backups",
            Kind::Web,
            crate::nightly::web_now,
        );
        r.on(
            "POST",
            "/api/v1/web/backups/restore",
            Kind::Web,
            crate::update::restore,
        );
        r.on(
            "PUT",
            "/api/v1/web/backups",
            Kind::Web,
            crate::nightly::web_keep,
        );
        r.on(
            "GET",
            "/api/v1/web/backups/phone/(bak_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::backups::web_download,
        );
        r.on(
            "GET",
            "/api/v1/web/activity",
            Kind::Web,
            crate::activity::list,
        );
        r.on(
            "GET",
            "/api/v1/web/deleted",
            Kind::Web,
            crate::weblists::deleted,
        );
        r.on(
            "POST",
            "/api/v1/web/deleted/restore",
            Kind::Web,
            crate::weblists::restore,
        );
        r.on(
            "GET",
            "/api/v1/web/list/([a-z][a-z-]*)",
            Kind::Web,
            crate::weblists::list,
        );
        // Plenty Find and Refuel's country maps (`maps-tiles`), before Plenty Maps' `/api/v1/maps/<name>`
        r.on(
            "GET",
            "/api/v1/maps/countries",
            Kind::Phone,
            crate::maptiles::list,
        );
        r.on(
            "POST",
            "/api/v1/maps/country",
            Kind::Phone,
            crate::maptiles::ask,
        );
        r.on(
            "GET",
            "/api/v1/maps/t/([A-Za-z0-9_-]{22})/([A-Z]{2})\\.pmtiles",
            Kind::Open,
            crate::maptiles::tiles,
        );
        r.on(
            "GET",
            "/api/v1/maps/t/([A-Za-z0-9_-]{22})/fonts/([A-Za-z0-9%, _-]{1,120})/([0-9]{1,5}-[0-9]{1,5})\\.pbf",
            Kind::Open,
            crate::maptiles::font,
        );
        // person photos
        r.on(
            "PUT",
            "/api/v1/people/photo",
            Kind::PhoneRaw,
            crate::photos::put,
        );
        r.on(
            "DELETE",
            "/api/v1/people/photo",
            Kind::Phone,
            crate::photos::remove,
        );
        r.on(
            "GET",
            "/api/v1/people/photos",
            Kind::Phone,
            crate::photos::list,
        );
        r.on(
            "GET",
            "/api/v1/people/(per_[A-Za-z0-9_-]{8})/photo",
            Kind::PhoneOut,
            crate::photos::get,
        );
        r.on("GET", "/api/v1/maps", Kind::Phone, crate::maps::get_list);
        r.on(
            "GET",
            "/api/v1/maps/([^/]+)",
            Kind::PhoneOut,
            crate::maps::send,
        );
        r.on(
            "PUT",
            "/api/v1/maps/([^/]+)",
            Kind::PhoneStream,
            crate::maps::phone_put,
        );
        r.on(
            "GET",
            "/api/v1/plants/sensors",
            Kind::Phone,
            crate::plants::sensors,
        );
        r.on(
            "POST",
            "/api/v1/plants/identify",
            Kind::Phone,
            crate::plants::identify,
        );
        r.on("POST", "/api/v1/plants/ai", Kind::Phone, crate::plants::ai);
        r.on(
            "GET",
            "/api/v1/web/plants",
            Kind::Web,
            crate::plants::web_status,
        );
        r.on(
            "PUT",
            "/api/v1/web/plants/identify",
            Kind::Web,
            crate::plants::web_identify,
        );
        r.on(
            "PUT",
            "/api/v1/web/plants/ai",
            Kind::Web,
            crate::plants::web_ai,
        );
        r.on(
            "GET",
            "/api/v1/web/maps/countries",
            Kind::Web,
            crate::maptiles::web_list,
        );
        r.on(
            "POST",
            "/api/v1/web/maps/countries",
            Kind::Web,
            crate::maptiles::web_add,
        );
        r.on(
            "PUT",
            "/api/v1/web/maps/countries",
            Kind::Web,
            crate::maptiles::web_day,
        );
        r.on(
            "DELETE",
            "/api/v1/web/maps/countries/([A-Z]{2})",
            Kind::Web,
            crate::maptiles::web_remove,
        );
        r.on(
            "GET",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/photo",
            Kind::Web,
            crate::photos::get,
        );
        r.on("GET", "/api/v1/web/find/ha", Kind::Web, crate::find::web_ha);
        r.on(
            "PUT",
            "/api/v1/web/find/ha",
            Kind::Web,
            crate::find::web_ha_put,
        );
        r.on("GET", "/api/v1/web/maps", Kind::Web, crate::maps::get_list);
        r.on(
            "PUT",
            "/api/v1/web/maps",
            Kind::Web,
            crate::maps::web_prefer,
        );
        r.on(
            "PUT",
            "/api/v1/web/maps/([^/]+)",
            Kind::WebStream,
            crate::maps::web_put,
        );
        r.on(
            "DELETE",
            "/api/v1/web/maps/([^/]+)",
            Kind::Web,
            crate::maps::web_delete,
        );
        r.on(
            "GET",
            "/api/v1/music/config",
            Kind::Phone,
            crate::music::phone_config,
        );
        r.on(
            "POST",
            "/api/v1/music/requests",
            Kind::Phone,
            crate::music::request,
        );
        r.on(
            "GET",
            "/api/v1/music/requests",
            Kind::Phone,
            crate::music::my_requests,
        );
        r.on(
            "POST",
            "/api/v1/music/links",
            Kind::Phone,
            crate::music::links,
        );
        r.on(
            "POST",
            "/api/v1/music/finds",
            Kind::Phone,
            crate::music::add_find,
        );
        r.on(
            "GET",
            "/api/v1/music/finds",
            Kind::Phone,
            crate::music::my_finds,
        );
        r.on(
            "POST",
            "/api/v1/music/finds/remove",
            Kind::Phone,
            crate::music::remove_finds,
        );
        r.on(
            "GET",
            "/api/v1/music/accounts",
            Kind::Phone,
            crate::music::accounts,
        );
        r.on(
            "POST",
            "/api/v1/music/accounts/link",
            Kind::Phone,
            crate::music::link,
        );
        r.on(
            "PUT",
            "/api/v1/music/nowplaying",
            Kind::Phone,
            crate::music::put_now_playing,
        );
        r.on(
            "GET",
            "/api/v1/music/nowplaying",
            Kind::Phone,
            crate::music::now_playing,
        );
        r.on(
            "PUT",
            "/api/v1/web/music/servers",
            Kind::Web,
            crate::music::put_server,
        );
        r.on(
            "PATCH",
            "/api/v1/web/music/servers/(jf_[A-Za-z0-9_-]{8})",
            Kind::Web,
            crate::music::patch_server,
        );
        r.on(
            "DELETE",
            "/api/v1/web/music/servers/(jf_[A-Za-z0-9_-]{8})",
            Kind::Web,
            crate::music::remove_server,
        );
        r.on("GET", "/api/v1/web/music", Kind::Web, crate::music::status);
        r.on(
            "PUT",
            "/api/v1/web/music/lidarr",
            Kind::Web,
            crate::music::connect_lidarr,
        );
        r.on(
            "PUT",
            "/api/v1/web/music/assistant",
            Kind::Web,
            crate::music::set_music_assistant,
        );
        r.on(
            "PATCH",
            "/api/v1/web/music",
            Kind::Web,
            crate::music::set_options,
        );
        r.on(
            "DELETE",
            "/api/v1/web/music/(lidarr|assistant)",
            Kind::Web,
            crate::music::disconnect,
        );
        r.on(
            "POST",
            "/api/v1/web/music/requests/(req_[A-Za-z0-9_-]{8})/(approve|refuse)",
            Kind::Web,
            crate::music::decide,
        );
        r.on(
            "POST",
            "/api/v1/ha/calendar",
            Kind::Phone,
            crate::ha::edit_calendar_event,
        );
        r.on(
            "GET",
            "/api/v1/ha/entities",
            Kind::Phone,
            crate::ha::app_entities,
        );
        r.on(
            "POST",
            "/api/v1/ha/service",
            Kind::Phone,
            crate::ha::app_service,
        );
        r.on(
            "POST",
            "/api/v1/ha/event",
            Kind::Phone,
            crate::ha::app_event,
        );
        // 0.34.0: Plenty Code Scanner's Home Assistant tags (feature ha-tags); /api/ha/tag is the same call
        r.on("POST", "/api/v1/ha/tag", Kind::Phone, crate::ha::app_tag);
        r.on("POST", "/api/ha/tag", Kind::Phone, crate::ha::app_tag);
        r.on(
            "GET",
            "/api/v1/web/ha/entities",
            Kind::Web,
            crate::ha::controllable,
        );
        r.on("GET", "/api/v1/web/ha", Kind::Web, crate::ha::web_status);
        r.on("PUT", "/api/v1/web/ha", Kind::Web, crate::ha::connect);
        r.on("PATCH", "/api/v1/web/ha", Kind::Web, crate::ha::patch);
        r.on(
            "POST",
            "/api/v1/web/ha/sync",
            Kind::Web,
            crate::ha::sync_now,
        );
        r.on("DELETE", "/api/v1/web/ha", Kind::Web, crate::ha::disconnect);
        // Plenty Refuel: prices and chargers the server fetches for the household, and the admin's keys
        r.on(
            "GET",
            "/api/v1/refuel/sources",
            Kind::Phone,
            crate::refuel::sources,
        );
        r.on(
            "GET",
            "/api/v1/refuel/stations",
            Kind::Phone,
            crate::refuel::stations,
        );
        r.on(
            "GET",
            "/api/v1/refuel/prices",
            Kind::Phone,
            crate::refuel::prices,
        );
        r.on(
            "GET",
            "/api/v1/refuel/history",
            Kind::Phone,
            crate::refuel::history,
        );
        r.on(
            "GET",
            "/api/v1/refuel/area",
            Kind::Phone,
            crate::refuel::area,
        );
        r.on(
            "GET",
            "/api/v1/refuel/chargers",
            Kind::Phone,
            crate::refuel::chargers_get,
        );
        r.on(
            "GET",
            "/api/v1/web/refuel",
            Kind::Web,
            crate::refuel::web_get,
        );
        r.on(
            "PATCH",
            "/api/v1/web/refuel",
            Kind::Web,
            crate::refuel::web_patch,
        );
        r.on(
            "PUT",
            "/api/v1/web/refuel/states/(qld|nsw|wa|sa|vic|nt)",
            Kind::Web,
            crate::refuel::web_put_state,
        );
        r.on(
            "POST",
            "/api/v1/web/refuel/refresh",
            Kind::Web,
            crate::refuel::web_refresh,
        );
        r.on(
            "GET",
            "/api/v1/web/restock",
            Kind::Web,
            crate::restock::view,
        );
        for m in ["GET", "POST", "PUT", "PATCH", "DELETE"] {
            r.on(
                m,
                "/api/v1/web/restock/api/([a-z/-]+|phones/[A-Za-z0-9_-]{1,64})",
                Kind::Web,
                crate::restock::api,
            );
        }
        r.on(
            "POST",
            "/api/v1/web/restock/passphrase",
            Kind::Web,
            crate::restock::passphrase,
        );
        r.on(
            "POST",
            "/api/v1/web/restock/phone-backup/([A-Za-z0-9_-]{1,64})",
            Kind::Web,
            crate::restock::phone_backup,
        );
        r.on(
            "POST",
            "/api/v1/web/restock/backup",
            Kind::Web,
            crate::restock::backup_file,
        );
        r.on(
            "PUT",
            "/api/v1/web/restock/move",
            Kind::WebStream,
            crate::restock::receive,
        );
        r.on(
            "POST",
            "/api/v1/web/restock/move",
            Kind::Web,
            crate::restock::finish_move,
        );
        r.on(
            "POST",
            "/api/v1/web/restock/put-back",
            Kind::Web,
            crate::restock::put_back,
        );
        r.on(
            "PUT",
            "/api/v1/inbox-key",
            Kind::Phone,
            crate::parcels::set_inbox_key,
        );
        r.on("GET", "/api/v1/people", Kind::Phone, crate::parcels::people);
        r.on(
            "POST",
            "/api/v1/parcels",
            Kind::Phone,
            crate::parcels::create,
        );
        r.on(
            "PUT",
            "/api/v1/parcels/(pcl_[A-Za-z0-9_-]{16})/body",
            Kind::PhoneStream,
            crate::parcels::receive,
        );
        r.on("GET", "/api/v1/parcels", Kind::Phone, crate::parcels::list);
        r.on(
            "GET",
            "/api/v1/parcels/limits",
            Kind::Phone,
            crate::parcels::limits_get,
        );
        r.on(
            "GET",
            "/api/v1/parcels/(pcl_[A-Za-z0-9_-]{16})/body",
            Kind::PhoneOut,
            crate::parcels::send,
        );
        r.on(
            "DELETE",
            "/api/v1/parcels/(pcl_[A-Za-z0-9_-]{16})",
            Kind::Phone,
            crate::parcels::remove,
        );
        r.on(
            "GET",
            "/api/v1/web/parcels",
            Kind::Web,
            crate::parcels::web_get,
        );
        r.on(
            "PUT",
            "/api/v1/web/parcels",
            Kind::Web,
            crate::parcels::web_put,
        );
        r.on(
            "POST",
            "/api/v1/links/refresh",
            Kind::Phone,
            crate::links::phone_refresh,
        );
        r.on(
            "POST",
            "/api/v1/links",
            Kind::Phone,
            crate::links::phone_add,
        );
        r.on(
            "PATCH",
            "/api/v1/links/(cal_[A-Za-z0-9_-]{12})",
            Kind::Phone,
            crate::links::phone_patch,
        );
        r.on(
            "DELETE",
            "/api/v1/links/(cal_[A-Za-z0-9_-]{12})",
            Kind::Phone,
            crate::links::phone_delete,
        );
        r.on(
            "POST",
            "/api/v1/web/links",
            Kind::Web,
            crate::links::web_add,
        );
        r.on(
            "GET",
            "/api/v1/web/links",
            Kind::Web,
            crate::links::web_status,
        );
        r.on(
            "POST",
            "/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})/refresh",
            Kind::Web,
            crate::links::web_refresh,
        );
        r.on(
            "PATCH",
            "/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::links::web_patch,
        );
        r.on(
            "DELETE",
            "/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::links::web_delete,
        );
        r.on(
            "GET",
            "/api/v1/feeds/calendars/([A-Za-z0-9_.:-]{1,128})",
            Kind::Phone,
            crate::publiclinks::phone_feed_get,
        );
        r.on(
            "POST",
            "/api/v1/feeds/calendars/([A-Za-z0-9_.:-]{1,128})",
            Kind::Phone,
            crate::publiclinks::phone_feed_make,
        );
        r.on(
            "DELETE",
            "/api/v1/feeds/calendars/([A-Za-z0-9_.:-]{1,128})",
            Kind::Phone,
            crate::publiclinks::phone_feed_drop,
        );
        r.on(
            "GET",
            "/api/v1/web/feeds/calendars/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::publiclinks::web_feed_get,
        );
        r.on(
            "POST",
            "/api/v1/web/feeds/calendars/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::publiclinks::web_feed_make,
        );
        r.on(
            "DELETE",
            "/api/v1/web/feeds/calendars/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::publiclinks::web_feed_drop,
        );
        r.on(
            "GET",
            "/api/v1/feed/([A-Za-z0-9_-]{32})\\.ics",
            Kind::Open,
            crate::publiclinks::feed_ics,
        );
        r.on(
            "GET",
            "/api/v1/feed/([A-Za-z0-9_-]{32})\\.rss",
            Kind::Open,
            crate::bookmarks::rss,
        );
        r.on(
            "GET",
            "/api/v1/web/public/(calendars|notes|todo)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::publiclinks::web_link_get,
        );
        r.on(
            "PUT",
            "/api/v1/web/public/(calendars|notes|todo)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::publiclinks::web_link_put,
        );
        r.on(
            "DELETE",
            "/api/v1/web/public/(calendars|notes|todo)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::publiclinks::web_link_drop,
        );
        r.on(
            "GET",
            "/api/v1/public-links/(calendars|notes|todo|bookmarks|contacts|mycard)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Phone,
            crate::publiclinks::phone_link_get,
        );
        r.on(
            "PUT",
            "/api/v1/public-links/(calendars|notes|todo|bookmarks|contacts|mycard)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Phone,
            crate::publiclinks::phone_link_put,
        );
        r.on(
            "DELETE",
            "/api/v1/public-links/(calendars|notes|todo|bookmarks|contacts|mycard)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Phone,
            crate::publiclinks::phone_link_drop,
        );
        r.on(
            "GET",
            "/api/v1/public",
            Kind::Open,
            crate::publiclinks::public_get,
        );
        r.on(
            "POST",
            "/api/v1/public",
            Kind::Open,
            crate::publiclinks::public_post,
        );
        r.on(
            "GET",
            "/api/v1/web/calendar",
            Kind::Web,
            crate::publiclinks::web_calendar,
        );
        r.on(
            "POST",
            "/api/v1/web/inside/(calendars|todo)/([A-Za-z0-9_.:-]{1,128})",
            Kind::Web,
            crate::publiclinks::web_inside,
        );
        r.on(
            "GET",
            "/api/v1/web/update",
            Kind::Web,
            crate::update::status,
        );
        r.on(
            "POST",
            "/api/v1/web/update",
            Kind::Web,
            crate::update::start,
        );
        r.on(
            "GET",
            "/api/v1/web/download/([a-z][a-z-]*)",
            Kind::Web,
            crate::download::web_get,
        );
        r.on(
            "POST",
            "/api/v1/web/download/([a-z][a-z-]*)",
            Kind::Web,
            crate::download::web_post,
        );
        r.on(
            "GET",
            "/api/v1/mine/deleted",
            Kind::Phone,
            crate::download::mine_deleted,
        );
        r.on(
            "POST",
            "/api/v1/mine/deleted/restore",
            Kind::Phone,
            crate::download::mine_restore,
        );
        // 0.36.2: deleted things go for good, their kept copy and versions at once (feature `delete-forget`)
        r.on(
            "POST",
            "/api/v1/mine/deleted/forget",
            Kind::Phone,
            crate::history::forget,
        );
        r.on(
            "GET",
            "/api/v1/mine/download/([a-z][a-z-]*)",
            Kind::Phone,
            crate::download::mine_get,
        );
        r.on(
            "POST",
            "/api/v1/mine/download/([a-z][a-z-]*)",
            Kind::Phone,
            crate::download::mine_post,
        );
        // 0.36.0, the foundations: server health, roles, the household's region and defaults, instant sync,
        // requests to the admins, email and Who saw what
        r.on("GET", "/api/v1/web/health", Kind::Web, crate::health::web);
        r.on("GET", "/api/v1/web/roles", Kind::Web, crate::roles::list);
        r.on(
            "PUT",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/role",
            Kind::Web,
            crate::roles::put,
        );
        r.on(
            "GET",
            "/api/v1/web/household",
            Kind::Web,
            crate::household::web_get,
        );
        r.on(
            "PUT",
            "/api/v1/web/household",
            Kind::Web,
            crate::household::web_put,
        );
        r.on("GET", "/api/v1/web/push", Kind::Web, crate::push::web_get);
        r.on("PUT", "/api/v1/web/push", Kind::Web, crate::push::web_put);
        r.on("PUT", "/api/v1/push", Kind::Phone, crate::push::put);
        r.on("DELETE", "/api/v1/push", Kind::Phone, crate::push::remove);
        r.on(
            "POST",
            "/api/v1/requests",
            Kind::Phone,
            crate::requests::ask,
        );
        r.on(
            "GET",
            "/api/v1/requests",
            Kind::Phone,
            crate::requests::mine,
        );
        r.on(
            "GET",
            "/api/v1/web/requests",
            Kind::Web,
            crate::requests::web_list,
        );
        r.on(
            "POST",
            "/api/v1/web/requests/(req_[A-Za-z0-9_-]{8})/(allow|refuse)",
            Kind::Web,
            crate::requests::web_answer,
        );
        r.on("GET", "/api/v1/web/mail", Kind::Web, crate::mail::web_get);
        r.on("PUT", "/api/v1/web/mail", Kind::Web, crate::mail::web_put);
        r.on(
            "POST",
            "/api/v1/web/mail/test",
            Kind::Web,
            crate::mail::web_test,
        );
        r.on("GET", "/api/v1/mine/seen", Kind::Phone, crate::seen::mine);
        // 0.36.0, K9: passkeys and Pocket ID for the web page
        r.on(
            "GET",
            "/api/v1/web/passkeys",
            Kind::Web,
            crate::passkeys::list,
        );
        r.on(
            "POST",
            "/api/v1/web/passkeys/start",
            Kind::Web,
            crate::passkeys::add_start,
        );
        r.on(
            "POST",
            "/api/v1/web/passkeys",
            Kind::Web,
            crate::passkeys::add,
        );
        r.on(
            "DELETE",
            "/api/v1/web/passkeys/(key_[A-Za-z0-9_-]{8})",
            Kind::Web,
            crate::passkeys::remove,
        );
        r.on(
            "POST",
            "/api/v1/web/login/passkey/start",
            Kind::Open,
            crate::passkeys::login_start,
        );
        r.on(
            "POST",
            "/api/v1/web/login/passkey",
            Kind::Open,
            crate::passkeys::login,
        );
        r.on("GET", "/api/v1/web/oidc", Kind::Web, crate::oidc::web_get);
        r.on("PUT", "/api/v1/web/oidc", Kind::Web, crate::oidc::web_put);
        r.on(
            "POST",
            "/api/v1/web/oidc/link",
            Kind::Web,
            crate::oidc::link_start,
        );
        r.on(
            "DELETE",
            "/api/v1/web/oidc/link",
            Kind::Web,
            crate::oidc::unlink,
        );
        r.on(
            "POST",
            "/api/v1/web/login/oidc/start",
            Kind::Open,
            crate::oidc::login_start,
        );
        r.on(
            "POST",
            "/api/v1/web/login/oidc",
            Kind::Open,
            crate::oidc::finish,
        );
        // 0.36.0: Safety reset (F4) and Emergency access (F7)
        r.on(
            "GET",
            "/api/v1/mine/safety-reset",
            Kind::Phone,
            crate::safety::preview,
        );
        r.on(
            "POST",
            "/api/v1/mine/safety-reset",
            Kind::Phone,
            crate::safety::reset,
        );
        r.on(
            "GET",
            "/api/v1/mine/emergency",
            Kind::Phone,
            crate::emergency::mine,
        );
        r.on(
            "PUT",
            "/api/v1/mine/emergency",
            Kind::Phone,
            crate::emergency::put,
        );
        r.on(
            "POST",
            "/api/v1/mine/emergency/(emg_[A-Za-z0-9_-]{8})/refuse",
            Kind::Phone,
            crate::emergency::refuse,
        );
        r.on(
            "POST",
            "/api/v1/emergency/(per_[A-Za-z0-9_-]{8})/ask",
            Kind::Phone,
            crate::emergency::ask,
        );
        r.on(
            "GET",
            "/api/v1/emergency/(per_[A-Za-z0-9_-]{8})/download/([a-z][a-z-]*)",
            Kind::Phone,
            crate::emergency::download,
        );
        // 0.36.0 (PRIV-02): every phone in this person's name
        r.on(
            "GET",
            "/api/v1/mine/phones",
            Kind::Phone,
            crate::safety::phones,
        );
        // 0.36.0 (ENG-10): the mass-delete brake
        r.on(
            "GET",
            "/api/v1/mine/deletes/held",
            Kind::Phone,
            crate::brake::mine,
        );
        r.on(
            "POST",
            "/api/v1/mine/deletes/held/(del_[A-Za-z0-9_-]{8})",
            Kind::Phone,
            crate::brake::mine_answer,
        );
        r.on(
            "GET",
            "/api/v1/web/deletes/held",
            Kind::Web,
            crate::brake::web_list,
        );
        r.on(
            "POST",
            "/api/v1/web/deletes/held/(del_[A-Za-z0-9_-]{8})",
            Kind::Web,
            crate::brake::web_answer,
        );
        r.on(
            "GET",
            "/api/v1/web/delete-brake",
            Kind::Web,
            crate::brake::web_limits,
        );
        r.on(
            "PUT",
            "/api/v1/web/delete-brake",
            Kind::Web,
            crate::brake::web_set_limits,
        );
        r.on(
            "POST",
            "/api/v1/web/deleted/bring-back",
            Kind::Web,
            crate::brake::bring_back,
        );
        // 0.36.1 (TALK-03): household messages, Ring a phone and I'm OK
        r.on(
            "GET",
            "/api/v1/mine/household-messages",
            Kind::Phone,
            crate::messages::mine,
        );
        r.on(
            "PUT",
            "/api/v1/mine/household-messages",
            Kind::Phone,
            crate::messages::put,
        );
        r.on(
            "GET",
            "/api/v1/household-messages",
            Kind::Phone,
            crate::messages::list,
        );
        r.on(
            "POST",
            "/api/v1/household-messages",
            Kind::Phone,
            crate::messages::send,
        );
        r.on(
            "POST",
            "/api/v1/household-messages/ack",
            Kind::Phone,
            crate::messages::ack,
        );
        // 0.36.4 (A6, X13): the I'm OK check
        r.on(
            "GET",
            "/api/v1/mine/ok-check",
            Kind::Phone,
            crate::messages::ok_get,
        );
        r.on(
            "PUT",
            "/api/v1/mine/ok-check",
            Kind::Phone,
            crate::messages::ok_put,
        );
        r.on(
            "POST",
            "/api/v1/mine/ok-check/ok",
            Kind::Phone,
            crate::messages::ok_answered,
        );
        // 0.36.2: invite links that end (K13), the old devices tidy-up (K25) and history on the server (K7)
        r.on(
            "GET",
            "/api/v1/web/invite-links",
            Kind::Web,
            crate::invites::list,
        );
        r.on(
            "POST",
            "/api/v1/web/invite-links",
            Kind::Web,
            crate::invites::make,
        );
        r.on(
            "POST",
            "/api/v1/web/invite-links/(inv_[A-Za-z0-9_-]{8})/end",
            Kind::Web,
            crate::invites::end,
        );
        r.on(
            "GET",
            "/api/v1/web/device-tidy",
            Kind::Web,
            crate::devtidy::get,
        );
        r.on(
            "PUT",
            "/api/v1/web/device-tidy",
            Kind::Web,
            crate::devtidy::put,
        );
        r.on(
            "GET",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/devices",
            Kind::Web,
            crate::devtidy::person,
        );
        r.on(
            "POST",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/devices/disconnect",
            Kind::Web,
            crate::devtidy::disconnect_some,
        );
        r.on(
            "POST",
            "/api/v1/web/devices/undo",
            Kind::Web,
            crate::devtidy::undo,
        );
        r.on("GET", "/api/v1/web/history", Kind::Web, crate::history::get);
        r.on("PUT", "/api/v1/web/history", Kind::Web, crate::history::put);
        r.on(
            "POST",
            "/api/v1/history/([a-z]+)/([A-Za-z0-9_.:-]{1,128})/put-back",
            Kind::Phone,
            crate::history::put_back,
        );
        // 0.36.2 (K14): guests with an end date
        // 0.36.2 (K17): the storage clean-up helper
        r.on(
            "GET",
            "/api/v1/web/storage/people/(per_[A-Za-z0-9_-]{8})",
            Kind::Web,
            crate::storage::person,
        );
        r.on(
            "POST",
            "/api/v1/web/storage/people/(per_[A-Za-z0-9_-]{8})/tidy",
            Kind::Web,
            crate::storage::tidy,
        );
        // 0.36.2 (K18): the admin's letter
        r.on("GET", "/api/v1/web/letter", Kind::Web, crate::letter::get);
        r.on("PUT", "/api/v1/web/letter", Kind::Web, crate::letter::put);
        // 0.36.2 (K22): move or merge one person's data into another's
        r.on(
            "GET",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/merge",
            Kind::Web,
            crate::merge::preview,
        );
        r.on(
            "POST",
            "/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/merge",
            Kind::Web,
            crate::merge::merge,
        );
        r.on(
            "POST",
            "/api/v1/web/merge/undo",
            Kind::Web,
            crate::merge::undo,
        );
        r.on(
            "GET",
            "/api/v1/web/test-restore",
            Kind::Web,
            crate::testrestore::get,
        );
        r.on(
            "PUT",
            "/api/v1/web/test-restore",
            Kind::Web,
            crate::testrestore::put,
        );
        r.on(
            "POST",
            "/api/v1/web/test-restore/now",
            Kind::Web,
            crate::testrestore::now,
        );
        r.on("GET", "/api/v1/web/offsite", Kind::Web, crate::offsite::get);
        r.on("PUT", "/api/v1/web/offsite", Kind::Web, crate::offsite::put);
        r.on("GET", "/api/v1/web/away", Kind::Web, crate::away::get);
        r.on("PUT", "/api/v1/web/away", Kind::Web, crate::away::put);
        r.on("GET", "/api/v1/away/check", Kind::Phone, crate::away::check);
        r.on(
            "GET",
            "/api/v1/web/member-pack",
            Kind::Web,
            crate::pack::get,
        );
        r.on(
            "POST",
            "/api/v1/web/member-pack",
            Kind::Web,
            crate::pack::make,
        );
        r.on(
            "GET",
            "/api/v1/switching",
            Kind::Phone,
            crate::switching::get,
        );
        // 0.36.3 (K3): a copy to a friend's Plenty Connect (the calls between the two servers are in http.rs)
        r.on(
            "GET",
            "/api/v1/web/friends",
            Kind::Web,
            crate::friend::web_get,
        );
        r.on(
            "PUT",
            "/api/v1/web/friends",
            Kind::Web,
            crate::friend::web_settings,
        );
        r.on(
            "POST",
            "/api/v1/web/friends/code",
            Kind::Web,
            crate::friend::web_code,
        );
        r.on(
            "POST",
            "/api/v1/web/friends/join",
            Kind::Web,
            crate::friend::web_join,
        );
        r.on(
            "POST",
            "/api/v1/web/friends/(frd_[A-Za-z0-9_-]{12})/confirm",
            Kind::Web,
            crate::friend::web_confirm,
        );
        r.on(
            "PUT",
            "/api/v1/web/friends/(frd_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::friend::web_put,
        );
        r.on(
            "POST",
            "/api/v1/web/friends/(frd_[A-Za-z0-9_-]{12})/send",
            Kind::Web,
            crate::friend::web_send,
        );
        r.on(
            "POST",
            "/api/v1/web/friends/(frd_[A-Za-z0-9_-]{12})/keep",
            Kind::Web,
            crate::friend::web_keep,
        );
        r.on(
            "POST",
            "/api/v1/web/friends/(frd_[A-Za-z0-9_-]{12})/handback",
            Kind::Web,
            crate::friend::web_handback,
        );
        r.on(
            "DELETE",
            "/api/v1/web/friends/(frd_[A-Za-z0-9_-]{12})/copy",
            Kind::Web,
            crate::friend::web_delete_copy,
        );
        r.on(
            "DELETE",
            "/api/v1/web/friends/(frd_[A-Za-z0-9_-]{12})",
            Kind::Web,
            crate::friend::web_unpair,
        );
        r.on(
            "POST",
            "/api/v1/setup/from-friend",
            Kind::Open,
            crate::friend::from_friend,
        );
        r.on(
            "GET",
            "/api/v1/setup/from-friend",
            Kind::Open,
            crate::friend::from_friend_status,
        );
        // 0.36.2 (K2): CalDAV and CardDAV for other apps (off), and each person's app passwords
        r.on("GET", "/api/v1/web/dav", Kind::Web, crate::dav::web_get);
        r.on("PUT", "/api/v1/web/dav", Kind::Web, crate::dav::web_put);
        r.on("GET", "/api/v1/mine/dav", Kind::Phone, crate::dav::mine_get);
        r.on(
            "POST",
            "/api/v1/mine/dav/passwords",
            Kind::Phone,
            crate::dav::mine_make,
        );
        r.on(
            "DELETE",
            "/api/v1/mine/dav/passwords/(dav_[A-Za-z0-9_-]{11})",
            Kind::Phone,
            crate::dav::mine_remove,
        );
        r.on("GET", "/api/v1/web/guests", Kind::Web, crate::guests::list);
        // 0.36.3 (K15): the family emergency sheet, and giving it to a guest
        r.on(
            "PUT",
            "/api/v1/web/guests/(per_[A-Za-z0-9_-]{8})/sheet",
            Kind::Web,
            crate::guests::sheet,
        );
        r.on(
            "GET",
            "/api/v1/mine/sheet",
            Kind::Phone,
            crate::sheet::mine_get,
        );
        r.on(
            "PUT",
            "/api/v1/mine/sheet",
            Kind::Phone,
            crate::sheet::mine_put,
        );
        r.on("GET", "/api/v1/web/sheet", Kind::Web, crate::sheet::web_get);
        r.on("PUT", "/api/v1/web/sheet", Kind::Web, crate::sheet::web_put);
        r.on(
            "PUT",
            "/api/v1/web/sheet/settings",
            Kind::Web,
            crate::sheet::web_settings,
        );
        r.on("POST", "/api/v1/web/guests", Kind::Web, crate::guests::make);
        r.on(
            "POST",
            "/api/v1/web/guests/(per_[A-Za-z0-9_-]{8})/end",
            Kind::Web,
            crate::guests::end,
        );
        r.on("GET", "/api/v1/guests/on", Kind::Phone, crate::guests::on);
        r.on(
            "POST",
            "/api/v1/guests/(per_[A-Za-z0-9_-]{8})/sees",
            Kind::Phone,
            crate::guests::give,
        );
        r.on(
            "DELETE",
            "/api/v1/guests/(per_[A-Za-z0-9_-]{8})/sees",
            Kind::Phone,
            crate::guests::take_back,
        );
        r
    }

    fn on(&mut self, method: &'static str, pattern: &str, kind: Kind, handler: Handler) {
        self.add(method, pattern, kind, false, handler);
    }

    fn add(&mut self, method: &'static str, pattern: &str, kind: Kind, v2: bool, handler: Handler) {
        // a pattern that doesn't compile is a mistake in this file, found by the tests (`every_route_compiles`)
        if let Ok(re) = Regex::new(&format!("^(?:{pattern})$")) {
            self.0.push(Route {
                method,
                re,
                kind,
                v2,
                handler,
            });
        }
    }

    /// The route for this request, or Node's 404 / 405.
    fn find(&self, method: &str, path: &str) -> Result<&Route, HttpError> {
        if let Some(r) = self
            .0
            .iter()
            .find(|r| r.method == method && r.re.is_match(path))
        {
            return Ok(r);
        }
        if self.0.iter().any(|r| r.re.is_match(path)) {
            Err(HttpError::new(405, "method", "Not allowed."))
        } else {
            Err(HttpError::new(404, "not-found", "Nothing here."))
        }
    }

    /// The body limit for this request's route (8 MB, 50 MB for raw phone bodies; 0 for streamed ones), or the
    /// 404 / 405 before any body is read.
    pub fn body_limit(&self, method: &str, path: &str) -> Result<usize, HttpError> {
        let r = self.find(method, path)?;
        Ok(if r.kind.streaming() {
            0
        } else if r.kind == Kind::PhoneRaw {
            50 * 1024 * 1024
        } else {
            8 * 1024 * 1024
        })
    }

    /// Runs the request (`handle`), its body already read (and opened). Gives back the answer and the headers to set.
    pub fn handle(
        &self,
        app: &Arc<App>,
        req: Request<'_>,
        raw: Vec<u8>,
        stream: Option<crate::stream::BodyIn>,
    ) -> (Result<Answer, HttpError>, Vec<(&'static str, String)>) {
        let mut ctx = Ctx {
            app: Arc::clone(app),
            method: req.method.to_string(),
            m: Vec::new(),
            body: Value::Object(serde_json::Map::new()),
            raw,
            query: req.query.clone(),
            headers: req.headers.clone(),
            out_headers: Vec::new(),
            ip: String::new(),
            home: false,
            boxed: req.boxed,
            require_box: app.require_box,
            dev: None,
            me: None,
            token: None,
            stream,
        };
        let r = self.run(app, &req, &mut ctx);
        // phones removed by this request: their Restock phones inside go too (`onDeviceRemoved`)
        let removed = app
            .store()
            .map(|mut s| std::mem::take(&mut s.removed))
            .unwrap_or_default();
        crate::restock::devices_removed(app, removed);
        (r, std::mem::take(&mut ctx.out_headers))
    }

    fn run(&self, app: &Arc<App>, req: &Request<'_>, ctx: &mut Ctx) -> Result<Answer, HttpError> {
        let route = self.find(req.method, req.path)?;
        ctx.m = route
            .re
            .captures(req.path)
            .map(|c| {
                c.iter()
                    .skip(1)
                    .map(|g| g.map(|g| g.as_str().to_string()).unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default();
        ctx.ip = app.client_ip(req, &ctx.headers);
        let streaming = route.kind.streaming();
        if route.kind != Kind::PhoneRaw && !streaming && !ctx.raw.is_empty() {
            ctx.body = json::parse_body(&ctx.raw).map_err(|p| match p {
                json::BodyProblem::NotJson => HttpError::new(400, "json", "That isn't valid JSON."),
                json::BodyProblem::BadKey => HttpError::new(400, "json", "That has a name in it the server never takes (__proto__, constructor or prototype)."),
            })?;
        }
        if streaming && req.boxed {
            return Err(HttpError::new(
                400,
                "box",
                "Send big files without the encrypted link: they are checked by their sha256.",
            ));
        }
        ctx.home = app.at_home(req, &ctx.headers, &ctx.ip);
        if route.kind.phone() {
            let mut s = app.store()?;
            let house = s.house()?;
            if house.is_none() {
                return Err(HttpError::new(
                    409,
                    "not-set-up",
                    "This server isn't set up yet.",
                ));
            }
            let mut sha = None;
            if streaming {
                let x = ctx.header("x-content-sha256").unwrap_or_default();
                if !crate::is_sha256(&x) {
                    return Err(HttpError::new(
                        400,
                        "checksum",
                        "Send the file's sha256 in X-Content-SHA256.",
                    ));
                }
                sha = Some(x);
            }
            if app.require_box && !req.boxed && !streaming && route.kind != Kind::PhoneOut {
                return Err(HttpError::new(400, "box", NEED_BOX));
            }
            let auth = ctx.header("authorization");
            let dev = app.auth.check(
                &s,
                &crate::auth::Signed {
                    authorization: auth.as_deref(),
                    method: req.method,
                    path: req.path_and_query,
                    body: &ctx.raw,
                    body_hash: sha.as_deref(),
                    box_header: req.box_header.as_deref(),
                    need_v2: route.v2,
                },
            )?;
            s.touch_device(&dev.id, Some(&ctx.ip), None, None, None, None)?;
            // 0.21.0: an app an admin hasn't turned on can say hello, leave, and look after its joining, and nothing else
            let app_key = dev.app.clone().unwrap_or_default();
            // 0.30.0: an undecided app is switched on by its first sync; one an admin turned off stays off
            let may = if always_open(req.path) {
                crate::apps::May::Yes
            } else {
                crate::apps::allowed(house.as_ref(), &app_key)
            };
            if let crate::apps::May::SwitchOn(key) = may {
                crate::apps::switch_on(&mut s, key, Some(&dev.id))?;
            }
            if may == crate::apps::May::Off {
                let dev_name = if dev.name.is_empty() {
                    "A phone".to_string()
                } else {
                    dev.name.clone()
                };
                app.ask(&app_key, &dev_name);
                let name = crate::apps::entry_for(&app_key)
                    .map(|e| e.name)
                    .unwrap_or("That app");
                return Err(HttpError::new(403, "app-off", crate::apps::off_words(name)));
            }
            ctx.dev = Some(dev);
        } else if matches!(route.kind, Kind::Web | Kind::WebStream) {
            let s = app.store()?;
            let house = s.house()?;
            crate::web::same_origin(ctx, house.as_ref())?;
            if house.is_none() {
                return Err(HttpError::new(
                    409,
                    "not-set-up",
                    "This server isn't set up yet.",
                ));
            }
            let mut sha = None;
            if streaming {
                let x = ctx.header("x-content-sha256").unwrap_or_default();
                if !x.is_empty() && !crate::is_sha256(&x) {
                    return Err(HttpError::new(
                        400,
                        "checksum",
                        "That X-Content-SHA256 isn't a sha256.",
                    ));
                }
                sha = (!x.is_empty()).then_some(x);
            }
            if let Some(auth) = ctx.header("authorization") {
                // an admin's phone (the Plenty Connect app) does everything the web page does, with signed requests
                if app.require_box && !req.boxed && !streaming {
                    return Err(HttpError::new(400, "box", NEED_BOX));
                }
                if streaming && sha.is_none() {
                    return Err(HttpError::new(
                        400,
                        "checksum",
                        "Send the file's sha256 in X-Content-SHA256.",
                    ));
                }
                let dev = app.auth.check(
                    &s,
                    &crate::auth::Signed {
                        authorization: Some(&auth),
                        method: req.method,
                        path: req.path_and_query,
                        body: &ctx.raw,
                        body_hash: sha.as_deref(),
                        box_header: req.box_header.as_deref(),
                        need_v2: route.v2,
                    },
                )?;
                let p = s.person(&dev.person)?.filter(|p| p.admin).ok_or_else(|| {
                    HttpError::new(
                        403,
                        "admin",
                        "Only admins can do that. An admin can make you one.",
                    )
                })?;
                s.touch_device(&dev.id, Some(&ctx.ip), None, None, None, None)?;
                ctx.dev = Some(dev);
                ctx.me = Some(p);
            } else {
                let (token, person) = crate::web::need_web(ctx, &s)?;
                ctx.token = Some(token);
                ctx.me = Some(person);
            }
        }
        (route.handler)(ctx)
    }
}

impl Default for Routes {
    fn default() -> Self {
        Routes::new()
    }
}

fn health(c: &mut Ctx) -> Result<Answer, HttpError> {
    Ok(Answer::Json(health_json(c.app.started)))
}

/// Health's answer: the version this server was built as (server/Cargo.toml's), and when this process started, which
/// changes with every restart (the update flow waits for that, never for a version string).
fn health_json(started: i64) -> Value {
    json!({ "ok": true, "version": crate::VERSION, "started": started })
}

/// The server's key for the encrypted link; phones check it against the fingerprint in the QR code.
fn box_key(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let signing = if c.app.auth.allow_v1 {
        json!([1, 2])
    } else {
        json!([2])
    };
    Ok(Answer::Json(json!({
        "serverId": s.server_id,
        "key": s.box_key.pub_b64u,
        "fingerprint": plenty_crypto::boxv1::fingerprint(&s.box_key.spki),
        "signing": signing,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_reports_the_version_in_cargo_toml() {
        let h = health_json(5);
        assert_eq!(
            h.get("version").and_then(Value::as_str),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(h.get("started").and_then(Value::as_i64), Some(5));
        // read from server/Cargo.toml itself, so a typed version can never come back
        let toml = include_str!("../Cargo.toml");
        let line = toml
            .lines()
            .find(|l| l.starts_with("version = "))
            .unwrap_or_default();
        assert_eq!(line, format!("version = \"{}\"", crate::VERSION));
        assert_ne!(crate::VERSION, "0.32.0");
    }

    #[test]
    fn every_route_compiles() {
        assert_eq!(Routes::new().0.len(), 319);
    }

    #[test]
    fn unknown_paths_are_404_and_known_ones_with_another_method_405() {
        let r = Routes::new();
        assert_eq!(
            r.find("GET", "/api/v1/nope").err().map(|e| e.status),
            Some(404)
        );
        assert_eq!(
            r.find("POST", "/api/v1/health").err().map(|e| e.status),
            Some(405)
        );
        assert!(
            r.find("GET", "/api/v1/health/").is_err(),
            "the whole path, as Node's ^…$"
        );
        assert!(
            always_open("/api/v1/hello")
                && always_open("/api/v1/mine/x")
                && !always_open("/api/v1/sync")
                && !always_open("/api/v1/helloo")
                && always_open("/api/v1/push")
                && always_open("/api/v1/emergency/x")
        );
    }
}
