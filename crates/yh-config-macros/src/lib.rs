extern crate proc_macro;
use proc_macro::TokenStream;
use quote::quote;
use syn::{
    Data, DeriveInput, Fields, LitStr, Token, parse::Parse, parse::ParseStream, parse_macro_input,
};
struct ConfigAttr {
    desc_zh: Option<String>,
    desc_en: Option<String>,
    example: Option<String>,
}
impl Parse for ConfigAttr {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut desc_zh = None;
        let mut desc_en = None;
        let mut example = None;
        while !input.is_empty() {
            let name: syn::Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let val: LitStr = input.parse()?;
            match name.to_string().as_str() {
                "desc_zh" => desc_zh = Some(val.value()),
                "desc_en" => desc_en = Some(val.value()),
                "example" => example = Some(val.value()),
                _ => return Err(syn::Error::new(name.span(), "Unknown attribute")),
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(ConfigAttr {
            desc_zh,
            desc_en,
            example,
        })
    }
}
#[proc_macro_derive(ConfigDoc, attributes(config))]
pub fn derive_config_doc(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let mut fields_metadata = quote! {};
    if let Data::Struct(data) = &input.data
        && let Fields::Named(fields) = &data.fields
    {
        for field in &fields.named {
            let Some(field_name) = field.ident.as_ref() else {
                return syn::Error::new_spanned(field, "ConfigDoc only supports named fields")
                    .to_compile_error()
                    .into();
            };
            let field_name_str = field_name.to_string();
            let mut desc_zh = String::new();
            let mut desc_en = String::new();
            let mut example = String::new();
            let mut is_flatten = false;
            let mut is_skip = false;
            let mut has_config_attr = false;
            for attr in &field.attrs {
                if attr.path().is_ident("serde") {
                    let _ = attr.parse_nested_meta(|meta| {
                        if meta.path.is_ident("flatten") {
                            is_flatten = true;
                        } else if meta.path.is_ident("skip") {
                            is_skip = true;
                        }
                        Ok(())
                    });
                }
                if attr.path().is_ident("config")
                    && let Ok(config_attr) = attr.parse_args::<ConfigAttr>()
                {
                    has_config_attr = true;
                    if let Some(value) = config_attr.desc_zh {
                        desc_zh = value;
                    }
                    if let Some(value) = config_attr.desc_en {
                        desc_en = value;
                    }
                    if let Some(value) = config_attr.example {
                        example = value;
                    }
                }
            }
            if is_skip {
                continue;
            }
            if !has_config_attr {
                return syn::Error::new_spanned(field, "Each configuration field must include #[config(desc_zh = \"...\", desc_en = \"...\", example = \"...\")] metadata; section fields may omit example")
                    .to_compile_error()
                    .into();
            }
            if desc_zh.trim().is_empty() {
                return syn::Error::new_spanned(field, "Missing required config metadata: desc_zh")
                    .to_compile_error()
                    .into();
            }
            if desc_en.trim().is_empty() {
                return syn::Error::new_spanned(field, "Missing required config metadata: desc_en")
                    .to_compile_error()
                    .into();
            }
            let field_type = &field.ty;
            if is_flatten {
                fields_metadata.extend(quote! {
                    metadata.extend(<#field_type as ::yh_config_infra::traits::ConfigDocTrait>::get_config_metadata());
                });
            } else if !example.is_empty() {

                fields_metadata.extend(quote! {
                    metadata.push(::yh_config_infra::traits::ConfigMetadata {
                        key: #field_name_str.into(),
                        desc_zh: #desc_zh.into(),
                        desc_en: #desc_en.into(),
                        example: #example.into(),
                    });
                });
            } else {

                fields_metadata.extend(quote! {
                    let sub_meta = <#field_type as ::yh_config_infra::traits::ConfigDocTrait>::get_config_metadata();
                    if sub_meta.is_empty() && !#desc_zh.is_empty() {
                         metadata.push(::yh_config_infra::traits::ConfigMetadata {
                            key: #field_name_str.into(),
                            desc_zh: #desc_zh.into(),
                            desc_en: #desc_en.into(),
                            example: #example.into(),
                        });
                    } else {

                        if !#desc_zh.is_empty() {
                            metadata.push(::yh_config_infra::traits::ConfigMetadata {
                                key: #field_name_str.into(),
                                desc_zh: #desc_zh.into(),
                                desc_en: #desc_en.into(),
                                example: "{SECTION}".into(),
                            });
                        }
                        for mut m in sub_meta {
                            m.key = format!("{}.{}", #field_name_str, m.key).into();
                            metadata.push(m);
                        }
                    }
                });
            }
        }
    }
    let expanded = quote! {
        impl ::yh_config_infra::traits::ConfigDocTrait for #name {
            fn get_config_metadata() -> Vec<::yh_config_infra::traits::ConfigMetadata> {
                let mut metadata = Vec::new();
                #fields_metadata
                metadata
            }
        }
    };
    TokenStream::from(expanded)
}
