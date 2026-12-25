//! Resolves the load options of a case (CS-2.7) to the options the load call receives, giving
//! each omitted option its default from architecture section 3.5.

use menura_core::LoadOptions;

use crate::case::CaseLoadOptions;

/// The default extension namespace (architecture section 3.5, MDL-2.3).
#[cfg(feature = "duckdb")]
pub(crate) const DEFAULT_NAMESPACE: &str = "menura";

/// The load options of a case: each option the case sets, and the default for each it omits.
///
/// # Example
///
/// ```
/// use menura_conformance_runner::load_options::resolve_load_options;
/// use menura_core::OssieFormat;
///
/// let options = resolve_load_options(None);
/// assert_eq!(options.ossie_format, OssieFormat::Release);
/// assert_eq!(options.namespace, "menura");
/// ```
#[must_use]
pub fn resolve_load_options(case_options: Option<&CaseLoadOptions>) -> LoadOptions {
    let defaults = LoadOptions::default();
    let Some(case_options) = case_options else {
        return defaults;
    };
    let mut options = LoadOptions::default();
    options.grant_authenticated_to_all = case_options
        .grant_authenticated_to_all
        .unwrap_or(defaults.grant_authenticated_to_all);
    options.ossie_format = case_options.ossie_format.unwrap_or(defaults.ossie_format);
    options.namespace = case_options.namespace.clone().unwrap_or(defaults.namespace);
    options.model_name.clone_from(&case_options.model_name);
    options
}

#[cfg(test)]
mod tests {
    use menura_core::OssieFormat;

    use super::*;

    #[test]
    fn cs_2_7_an_omitted_load_options_member_gives_every_default() {
        let options = resolve_load_options(None);
        assert_eq!(options, LoadOptions::default());
        assert!(!options.grant_authenticated_to_all);
        assert_eq!(options.ossie_format, OssieFormat::Release);
        assert_eq!(options.namespace, "menura");
        assert_eq!(options.model_name, None);
        assert_eq!(options.data_source, None);
    }

    #[test]
    fn cs_2_7_an_omitted_option_takes_its_default() {
        let case_options = CaseLoadOptions {
            ossie_format: Some(OssieFormat::Development),
            ..CaseLoadOptions::default()
        };
        let options = resolve_load_options(Some(&case_options));
        assert_eq!(options.ossie_format, OssieFormat::Development);
        assert!(!options.grant_authenticated_to_all);
        assert_eq!(options.namespace, "menura");
        assert_eq!(options.model_name, None);
    }

    #[test]
    fn cs_2_7_every_option_the_case_sets_is_kept() {
        let case_options = CaseLoadOptions {
            ossie_format: Some(OssieFormat::Development),
            model_name: Some("shop".to_owned()),
            namespace: Some("acme".to_owned()),
            grant_authenticated_to_all: Some(true),
        };
        let options = resolve_load_options(Some(&case_options));
        let mut expected = LoadOptions::default();
        expected.grant_authenticated_to_all = true;
        expected.ossie_format = OssieFormat::Development;
        expected.namespace = "acme".to_owned();
        expected.model_name = Some("shop".to_owned());
        assert_eq!(options, expected);
    }
}
