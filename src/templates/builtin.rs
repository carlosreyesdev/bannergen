pub struct BuiltinTemplateSource {
    pub id: &'static str,
    pub manifest_json: &'static str,
    pub svg: &'static str,
}

pub const BUILTIN_TEMPLATES: &[BuiltinTemplateSource] = &[
    BuiltinTemplateSource {
        id: "personal-brand",
        manifest_json: include_str!("../../templates/personal-brand/template.json"),
        svg: include_str!("../../templates/personal-brand/template.svg"),
    },
    BuiltinTemplateSource {
        id: "company-cover",
        manifest_json: include_str!("../../templates/company-cover/template.json"),
        svg: include_str!("../../templates/company-cover/template.svg"),
    },
    BuiltinTemplateSource {
        id: "creator-spotlight",
        manifest_json: include_str!("../../templates/creator-spotlight/template.json"),
        svg: include_str!("../../templates/creator-spotlight/template.svg"),
    },
    BuiltinTemplateSource {
        id: "minimal-editorial",
        manifest_json: include_str!("../../templates/minimal-editorial/template.json"),
        svg: include_str!("../../templates/minimal-editorial/template.svg"),
    },
];
