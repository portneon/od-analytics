use std::path::Path;
use std::time::Duration;

use postgresql_embedded::blocking::PostgreSQL;
use postgresql_embedded::{Settings, VersionReq};

/// Must match backend/packaging/postgres-version.txt and the POSTGRESQL_VERSION
/// pinned at compile time in .cargo/config.toml -- the `bundled` feature embeds
/// exactly this version's binary into the compiled app at build time, so this
/// string has to request the same one at runtime or `setup()` tries to fetch a
/// different version over the network (defeating the point of bundling it).
const PG_VERSION: &str = "=16.16.0";

const DB_NAME: &str = "email_intel";
// postgresql_embedded's initialize() hardcodes the bootstrap role it actually creates to
// its own BOOTSTRAP_SUPERUSER constant ("postgres"), ignoring Settings.username entirely
// (confirmed by reading its source -- InitDbBuilder::from(&settings) is immediately
// followed by .username(BOOTSTRAP_SUPERUSER), overriding whatever username() set). A
// connection URL built with any other username authenticates against a role that was
// never created, which Postgres reports as a generic "password authentication failed"
// rather than "role does not exist", by design, so it doesn't leak which roles exist.
const DB_USER: &str = "postgres";
const DB_PASSWORD: &str = "email_intel";

pub struct Database {
    pub postgres: PostgreSQL,
    /// psycopg2-style URL, ready to hand to the backend as DATABASE_URL.
    pub url: String,
}

/// Starts a local, persistent Postgres cluster under `app_data_dir` (initializing
/// it on first run only -- `setup()` is a no-op once already installed/initdb'd)
/// and makes sure the app's database exists. Zero backend code changes needed:
/// backend/app/core/database.py already just connects to whatever DATABASE_URL
/// it's given.
pub fn start(app_data_dir: &Path, port: u16) -> Result<Database, Box<dyn std::error::Error>> {
    let settings = Settings {
        version: VersionReq::parse(PG_VERSION)?,
        installation_dir: app_data_dir.join("pg-install"),
        data_dir: app_data_dir.join("pgdata"),
        host: "127.0.0.1".to_string(),
        port,
        username: DB_USER.to_string(),
        password: DB_PASSWORD.to_string(),
        temporary: false,
        // The crate's own default is 5s (fine for an already-installed cluster's
        // start, but nowhere near enough for first-run extraction + initdb,
        // confirmed to fail with "deadline has elapsed" at the 5s default during
        // local testing). 120s covers a slow first run without hanging forever on
        // a genuinely broken install.
        timeout: Some(Duration::from_secs(120)),
        ..Default::default()
    };

    let mut postgres = PostgreSQL::new(settings);
    postgres.setup()?;
    // "UTC" is needed by sqlx (see below); "Asia/Kolkata" is backend/app/core/config.py's
    // DEFAULT_TIMEZONE, used literally in raw SQL timezone() calls by
    // backend/app/analytics/aggregation.py and timeline.py -- confirmed by reproducing the
    // actual failure against this embedded Postgres: every CSV upload's metrics-calculation
    // stage crashed with `psycopg2.errors.InvalidParameterValue: time zone "Asia/Kolkata"
    // not recognized`, which left every chart reading from the metrics tables empty and the
    // dataset's status stuck on FAILED, since that stage never got to write anything.
    ensure_timezone_zone(postgres.settings(), "UTC", &["Universal", "Etc/UTC", "Etc/GMT", "Zulu"])?;
    ensure_timezone_zone(postgres.settings(), "Asia/Kolkata", &["Asia/Calcutta"])?;
    postgres.start()?;

    if !postgres.database_exists(DB_NAME)? {
        postgres.create_database(DB_NAME)?;
    }

    let url = format!("postgresql+psycopg2://{DB_USER}:{DB_PASSWORD}@127.0.0.1:{port}/{DB_NAME}");
    Ok(Database { postgres, url })
}

/// This bundled Postgres distribution's zoneinfo data is missing some modern IANA zone
/// names while still shipping their older backward-compatible aliases (confirmed by
/// listing share/timezone/ on macOS: no top-level "UTC" or "Etc/UTC", and "Asia/Kolkata"
/// is absent even though "Asia/Calcutta" -- the same zone's old name -- is right there).
/// Postgres itself needs to resolve `name` by file, for two different callers: sqlx (used
/// internally by postgresql_embedded for create_database/database_exists) hardcodes
/// `TimeZone=UTC` in its connection startup packet, and the Python backend's analytics
/// queries pass DEFAULT_TIMEZONE ("Asia/Kolkata") literally into SQL `timezone()` calls.
/// Copying whichever candidate alias does exist onto `name` resolves both without patching
/// sqlx or changing what timezone anything is actually configured to use.
fn ensure_timezone_zone(settings: &postgresql_embedded::Settings, name: &str, candidates: &[&str]) -> std::io::Result<()> {
    let timezone_dir = settings.installation_dir.join("share").join("timezone");
    let target_path = timezone_dir.join(name);
    if target_path.exists() {
        return Ok(());
    }
    for candidate in candidates {
        let source = timezone_dir.join(candidate);
        if source.exists() {
            std::fs::copy(&source, &target_path)?;
            break;
        }
    }
    Ok(())
}
