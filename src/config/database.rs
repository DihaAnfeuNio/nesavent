use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    #[cfg(feature = "sqlite")]
    {
        if env.get::<String>("DB_CONNECTION").is_none() {
            database.default = "sqlite".into();
        }

        database
            .add_connection(
                "sqlite",
                ConnectionConfig::new("sqlite://storage/app/database.sqlite?mode=rwc")
                    .initialize("PRAGMA busy_timeout = 5000")
                    .initialize("PRAGMA foreign_keys = ON")
                    .initialize("PRAGMA journal_mode = WAL")
                    .initialize("PRAGMA synchronous = NORMAL"),
            )
            .apply_env(env);
    }

    #[cfg(all(feature = "postgres", not(feature = "sqlite")))]
    {
        if env.get::<String>("DB_CONNECTION").is_none() {
            database.default = "postgres".into();
        }

        database
            .add_connection(
                "postgres",
                ConnectionConfig::new("postgres://nesavent:nesavent@127.0.0.1:5432/nesavent"),
            )
            .apply_env(env);
    }

    database
}
