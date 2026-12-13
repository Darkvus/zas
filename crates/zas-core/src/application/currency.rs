//! Exchange rates. The only network request of Zas besides the update notice, and
//! like it, only when the user turned it on (`currency_rates` in the settings). The
//! rates come from the daily file of the European Central Bank, through `curl.exe`.

use std::path::PathBuf;
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, SystemTime};

use super::{Limits, ScriptExecutor};
use crate::domain::{parse_rates, ProcessSpec, RateTable};
use crate::infrastructure::{rates_are_fresh, RateCache};

pub const RATES_URL: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(15),
    max_output: 512 * 1024,
};

/// What Zas knows about the rates right now.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum RateState {
    /// The setting is off: nothing is fetched and nothing is asked.
    #[default]
    Off,
    /// On, and the first rates are not in yet.
    Loading,
    /// On, and there are no rates to use. Holds the reason.
    Failed(String),
    Ready(RateTable),
}

/// The rates in use, shared by the search and the thread that keeps them current.
#[derive(Default)]
pub struct CurrencyRates {
    state: RwLock<RateState>,
}

impl CurrencyRates {
    pub fn set(&self, state: RateState) {
        *self.state.write().unwrap_or_else(PoisonError::into_inner) = state;
    }

    pub fn get(&self) -> RateState {
        self.state
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Asks the ECB for the rates and checks that what came back is the rates.
pub fn fetch(executor: &dyn ScriptExecutor) -> Result<(String, RateTable), String> {
    let spec = ProcessSpec {
        program: "curl.exe".into(),
        args: ["-fsSL", "--max-time", "10", "-A", "zas", RATES_URL]
            .map(String::from)
            .into(),
        cwd: PathBuf::from("."),
    };
    let xml = executor
        .execute(&spec, LIMITS, &|| false)
        .map_err(|error| format!("{error:?}"))?;
    let table = parse_rates(&xml).ok_or("the answer of the ECB has no rates")?;
    Ok((xml, table))
}

/// Puts the best rates available into `rates`: the saved file when it is younger
/// than a day, otherwise a new download, which is then saved. If the download fails
/// an older saved file still serves. Returns why the download failed, if it did.
pub fn refresh(
    executor: &dyn ScriptExecutor,
    cache: &RateCache,
    rates: &CurrencyRates,
    now: SystemTime,
) -> Result<(), String> {
    let saved = cache
        .read()
        .and_then(|(xml, at)| parse_rates(&xml).map(|table| (table, at)));
    if let Some((table, at)) = &saved {
        if rates_are_fresh(*at, now) {
            rates.set(RateState::Ready(table.clone()));
            return Ok(());
        }
    }
    match fetch(executor) {
        Ok((xml, table)) => {
            rates.set(RateState::Ready(table));
            cache
                .write(&xml)
                .map_err(|error| format!("cannot save {}: {error}", cache.path().display()))
        }
        Err(reason) => {
            rates.set(match saved {
                Some((table, _)) => RateState::Ready(table),
                None => RateState::Failed(reason.clone()),
            });
            Err(reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Mutex;

    use super::*;
    use crate::application::ExecError;

    const XML: &str =
        "<Cube><Cube time='2026-12-12'><Cube currency='USD' rate='1.25'/></Cube></Cube>";

    /// Answers like curl would, and counts the calls.
    struct Curl {
        answer: Result<String, ExecError>,
        calls: Mutex<Vec<(String, Vec<String>)>>,
    }

    impl Curl {
        fn new(answer: Result<&str, ExecError>) -> Self {
            Self {
                answer: answer.map(String::from),
                calls: Mutex::default(),
            }
        }

        fn count(&self) -> usize {
            self.calls.lock().unwrap().len()
        }
    }

    impl ScriptExecutor for Curl {
        fn execute(
            &self,
            spec: &ProcessSpec,
            _: Limits,
            _: &(dyn Fn() -> bool + Sync),
        ) -> Result<String, ExecError> {
            self.calls
                .lock()
                .unwrap()
                .push((spec.program.clone(), spec.args.clone()));
            self.answer.clone()
        }

        fn start(&self, _: &ProcessSpec) -> Result<(), String> {
            unreachable!()
        }

        fn stream(
            &self,
            _: &ProcessSpec,
            _: usize,
            _: &mut (dyn FnMut(crate::application::StreamKind, &str) + Send),
            _: &(dyn Fn() -> bool + Sync),
        ) -> crate::application::RunEnd {
            unreachable!()
        }
    }

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("zas-{name}-{}", std::process::id())))
        }

        fn cache(&self) -> RateCache {
            RateCache::new(self.0.join("rates.xml"))
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn downloads_once_and_then_uses_the_saved_file_for_a_day() {
        let temp = Temp::new("rates-fresh");
        let (curl, rates) = (Curl::new(Ok(XML)), CurrencyRates::default());
        let now = SystemTime::now();
        refresh(&curl, &temp.cache(), &rates, now).unwrap();
        assert_eq!(curl.count(), 1);
        assert!(matches!(rates.get(), RateState::Ready(t) if t.date == "2026-12-12"));
        let call = curl.calls.lock().unwrap()[0].clone();
        assert_eq!(call.0, "curl.exe");
        assert_eq!(call.1.last().map(String::as_str), Some(RATES_URL));

        let again = CurrencyRates::default();
        refresh(
            &curl,
            &temp.cache(),
            &again,
            now + Duration::from_secs(3600),
        )
        .unwrap();
        assert_eq!(curl.count(), 1, "the saved file was fresh");
        assert!(matches!(again.get(), RateState::Ready(_)));

        refresh(
            &curl,
            &temp.cache(),
            &again,
            now + Duration::from_secs(90_000),
        )
        .unwrap();
        assert_eq!(curl.count(), 2, "a day later it asks again");
    }

    #[test]
    fn an_old_file_serves_when_the_download_fails() {
        let temp = Temp::new("rates-stale");
        temp.cache().write(XML).unwrap();
        let (curl, rates) = (
            Curl::new(Err(ExecError::TimedOut)),
            CurrencyRates::default(),
        );
        let later = SystemTime::now() + Duration::from_secs(3 * 86_400);
        assert!(refresh(&curl, &temp.cache(), &rates, later).is_err());
        assert!(matches!(rates.get(), RateState::Ready(_)));
    }

    #[test]
    fn without_a_file_a_failure_is_reported_and_nothing_is_saved() {
        let temp = Temp::new("rates-failed");
        let rates = CurrencyRates::default();
        let curl = Curl::new(Err(ExecError::TimedOut));
        assert!(refresh(&curl, &temp.cache(), &rates, SystemTime::now()).is_err());
        assert!(matches!(rates.get(), RateState::Failed(_)));
        assert_eq!(temp.cache().read(), None);
    }

    #[test]
    fn an_answer_that_is_not_the_rates_is_not_saved() {
        let temp = Temp::new("rates-garbage");
        let rates = CurrencyRates::default();
        let curl = Curl::new(Ok("<html>captive portal</html>"));
        assert!(refresh(&curl, &temp.cache(), &rates, SystemTime::now()).is_err());
        assert!(matches!(rates.get(), RateState::Failed(_)));
        assert_eq!(temp.cache().read(), None);
    }

    /// Asks the ECB for real, with the `curl.exe` of Windows: `-- --ignored` on Windows.
    #[test]
    #[ignore = "uses the network and needs curl.exe"]
    fn downloads_the_real_rates() {
        let (_, table) = fetch(&crate::infrastructure::StdExecutor).unwrap();
        println!("{}", table.date);
    }
}
