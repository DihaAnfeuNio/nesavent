use laravel::config::{Config, Section};

#[derive(Clone, Debug, Section)]
pub struct AppDomainsConfig {
    #[env("APP_DOMAIN")]
    pub app_domain: Option<String>,
    #[env("DASHBOARD_DOMAIN")]
    pub dashboard_domain: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDomains {
    pub scheme: String,
    pub public_host: String,
    pub dashboard_host: Option<String>,
    pub is_subdomain_split: bool,
    pub public_origin: String,
    pub dashboard_origin: String,
}

impl AppDomainsConfig {
    pub fn resolve(config: &Config) -> ResolvedDomains {
        let section = config.section::<Self>();
        let app_url = config.app.url.trim();
        let scheme = if app_url
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
        {
            "https".to_owned()
        } else {
            "http".to_owned()
        };

        let public_host = normalize_host(section.app_domain.as_deref())
            .or_else(|| extract_authority(app_url))
            .unwrap_or_else(|| "localhost:8000".to_owned());

        let dashboard_host =
            normalize_host(section.dashboard_domain.as_deref()).filter(|host| !host.eq_ignore_ascii_case(&public_host));

        let is_subdomain_split = dashboard_host.is_some();
        let public_origin = format!("{scheme}://{public_host}");
        let dashboard_origin = dashboard_host
            .as_ref()
            .map_or_else(|| public_origin.clone(), |host| format!("{scheme}://{host}"));

        ResolvedDomains {
            scheme,
            public_host,
            dashboard_host,
            is_subdomain_split,
            public_origin,
            dashboard_origin,
        }
    }
}

impl ResolvedDomains {
    pub fn is_dashboard_request(&self, host_header: Option<&str>) -> bool {
        let Some(configured) = self.dashboard_host.as_deref() else {
            return false;
        };
        let Some(incoming) = host_header.map(str::trim).filter(|value| !value.is_empty()) else {
            return false;
        };

        let configured_lower = configured.to_ascii_lowercase();
        let incoming_lower = incoming.to_ascii_lowercase();
        if configured_lower == incoming_lower {
            return true;
        }

        let (cfg_host, cfg_port) = split_host_port(&configured_lower);
        let (inc_host, inc_port) = split_host_port(&incoming_lower);
        if cfg_host != inc_host {
            return false;
        }

        match (cfg_port, inc_port) {
            (Some(c), Some(i)) => c == i,
            (None, None) => true,
            (None, Some(_)) => true,
            (Some(_), None) => split_host_port(&self.public_host).0 != cfg_host,
        }
    }

    pub fn trusted_hosts(&self, app_url: &str) -> Vec<String> {
        let mut hosts = Vec::new();
        let mut push_unique = |authority: &str| {
            let bare = split_host_port(&authority.to_ascii_lowercase()).0.to_owned();
            if !bare.is_empty() && !hosts.contains(&bare) {
                hosts.push(bare);
            }
        };

        if let Some(app_authority) = extract_authority(app_url) {
            push_unique(&app_authority);
        }
        push_unique(&self.public_host);
        if let Some(dashboard) = &self.dashboard_host {
            push_unique(dashboard);
        }

        hosts
    }
}

fn normalize_host(raw: Option<&str>) -> Option<String> {
    let trimmed = raw.map(str::trim).filter(|value| !value.is_empty())?;
    extract_authority(trimmed).or_else(|| Some(trimmed.to_ascii_lowercase()))
}

fn extract_authority(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    let without_scheme = if trimmed
        .get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
    {
        &trimmed[8..]
    } else if trimmed
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
    {
        &trimmed[7..]
    } else {
        trimmed
    };

    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .map(str::trim)
        .filter(|segment| !segment.is_empty())?;
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, right)| right);
    let cleaned = host_port.trim();
    (!cleaned.is_empty()).then(|| cleaned.to_ascii_lowercase())
}

fn split_host_port(authority: &str) -> (&str, Option<&str>) {
    if authority.starts_with('[')
        && let Some(end_bracket) = authority.find(']')
    {
        let host = &authority[..=end_bracket];
        let rest = &authority[end_bracket + 1..];
        if let Some(port) = rest.strip_prefix(':').filter(|p| !p.is_empty()) {
            return (host, Some(port));
        }
        return (host, None);
    }

    match authority.split_once(':') {
        Some((host, port)) if !port.is_empty() => (host, Some(port)),
        _ => (authority, None),
    }
}
