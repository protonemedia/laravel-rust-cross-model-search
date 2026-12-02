//! The `SearchResult` derive of `laravel-cross-model-search`. Use it through the
//! `cross_model_search` crate, which re-exports it.

#![warn(missing_docs)]

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Error, Fields, parse_macro_input};

/// Derive `SearchResult`, a `FromModel` implementation for each variant, and a `search` function
/// on an enum whose variants each hold one model, such as `enum Hit { Post(Post), Video(Video) }`.
#[proc_macro_derive(SearchResult)]
pub fn derive_search_result(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let Data::Enum(data) = &input.data else {
        return Err(Error::new(
            input.ident.span(),
            "`SearchResult` goes on an enum with a variant for each model, such as `enum Hit { Post(Post), Video(Video) }`",
        ));
    };
    if data.variants.is_empty() {
        return Err(Error::new(
            input.ident.span(),
            "a `SearchResult` enum needs a variant for each model it holds",
        ));
    }

    let name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    let krate = quote!(::cross_model_search);

    let mut decoders = Vec::new();
    let mut variants = Vec::new();
    for (index, variant) in data.variants.iter().enumerate() {
        let Fields::Unnamed(fields) = &variant.fields else {
            return Err(Error::new(
                variant.span(),
                "each variant of a `SearchResult` enum holds one model, as in `Post(Post)`",
            ));
        };
        let mut fields = fields.unnamed.iter();
        let (Some(field), None) = (fields.next(), fields.next()) else {
            return Err(Error::new(
                variant.span(),
                "each variant of a `SearchResult` enum holds one model, as in `Post(Post)`",
            ));
        };
        let model = &field.ty;
        let ident = &variant.ident;

        decoders.push(quote! {
            #index => #krate::Key::decode::<#model>(row, column),
        });
        variants.push(quote! {
            impl #impl_generics #krate::FromModel<#model> for #name #type_generics #where_clause {
                const VARIANT: usize = #index;

                fn from_model(model: #model) -> Self {
                    Self::#ident(model)
                }

                fn query() -> #krate::__private::Builder<#model> {
                    <#model>::query()
                }
            }
        });
    }
    Ok(quote! {
        impl #impl_generics #krate::SearchResult for #name #type_generics #where_clause {
            fn decode_key(
                variant: usize,
                row: &#krate::__private::AnyRow,
                column: &str,
            ) -> #krate::__private::Result<#krate::Key> {
                match variant {
                    #(#decoders)*
                    _ => #krate::__private::unknown_variant::<Self>(variant),
                }
            }
        }

        #(#variants)*

        impl #impl_generics #name #type_generics #where_clause {
            /// Start a search for `terms` through several models at once, which returns this type.
            pub fn search(terms: impl ::std::convert::Into<::std::string::String>) -> #krate::Search<Self> {
                #krate::Search::new(terms)
            }
        }
    })
}
