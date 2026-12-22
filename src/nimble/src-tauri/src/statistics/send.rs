use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Delivered,
    Lost,
    NeverConnected,
}

pub(super) fn official_address() -> Option<String> {
    let published = !cfg!(any(test, debug_assertions, feature = "simulated-keys"));
    option_env!("NIMBLE_STATS_URL")
        .filter(|_| published)
        .and_then(usable_address)
}

fn usable_address(address: &str) -> Option<String> {
    let address = address.trim();
    url::Url::parse(address)
        .is_ok_and(|url| url.scheme() == "https")
        .then(|| address.to_owned())
}

pub(super) fn post(address: &str, body: String, timeout: Duration) -> Outcome {
    tauri::async_runtime::block_on(async {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
        let client = reqwest::Client::builder()
            .user_agent("Nimble")
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(timeout)
            .build();
        let Ok(client) = client else {
            return Outcome::NeverConnected;
        };
        let sent = client
            .post(address)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await;
        match sent {
            Ok(response) if response.status().as_u16() == 204 => Outcome::Delivered,
            Ok(_) => Outcome::Lost,
            Err(error) if error.is_connect() => Outcome::NeverConnected,
            Err(_) => Outcome::Lost,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_build_has_no_address() {
        assert_eq!(official_address(), None);
    }

    #[test]
    fn only_a_secure_address_is_used() {
        assert_eq!(
            usable_address(" https://stats.example/v1/nimble\n").as_deref(),
            Some("https://stats.example/v1/nimble")
        );
        for unusable in ["", " ", "http://stats.example/v1/nimble", "stats.example"] {
            assert_eq!(usable_address(unusable), None, "{unusable:?}");
        }
    }
}
