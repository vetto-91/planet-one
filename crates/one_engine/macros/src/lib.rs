use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, GenericParam, parse_macro_input};

fn simple_marker_derive(input: TokenStream, trait_path: proc_macro2::TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let mut where_preds = where_clause.cloned();
    for p in &input.generics.params {
        if let GenericParam::Type(tp) = p {
            let id = &tp.ident;
            let pred: syn::WherePredicate = syn::parse_quote!(#id: 'static + Send + Sync);
            if let Some(ref mut wc) = where_preds {
                wc.predicates.push(pred);
            } else {
                where_preds = Some(syn::parse_quote!(where #pred));
            }
        }
    }
    TokenStream::from(quote! {
        impl #impl_generics #trait_path for #name #ty_generics #where_preds {}
    })
}

#[proc_macro_derive(Component, attributes(component, require))]
pub fn derive_component(input: TokenStream) -> TokenStream {
    simple_marker_derive(input, quote!(::one_engine::ecs::Component))
}

#[proc_macro_derive(Resource)]
pub fn derive_resource(input: TokenStream) -> TokenStream {
    simple_marker_derive(input, quote!(::one_engine::ecs::Resource))
}

#[proc_macro_derive(Message)]
pub fn derive_message(input: TokenStream) -> TokenStream {
    simple_marker_derive(input, quote!(::one_engine::ecs::Message))
}

#[proc_macro_derive(States)]
pub fn derive_states(input: TokenStream) -> TokenStream {
    simple_marker_derive(input, quote!(::one_engine::ecs::States))
}

#[proc_macro_derive(Asset, attributes(asset))]
pub fn derive_asset(input: TokenStream) -> TokenStream {
    simple_marker_derive(input, quote!(::one_engine::asset::Asset))
}

#[proc_macro_derive(Reflect, attributes(reflect))]
pub fn derive_reflect(input: TokenStream) -> TokenStream {
    simple_marker_derive(input, quote!(::one_engine::ecs::Reflect))
}

#[proc_macro_derive(
    AsBindGroup,
    attributes(uniform, texture, sampler, storage, bind_group_data)
)]
pub fn derive_as_bind_group(input: TokenStream) -> TokenStream {
    simple_marker_derive(input, quote!(::one_engine::render::AsBindGroup))
}

#[proc_macro_derive(SystemParam)]
pub fn derive_system_param(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let vis = &input.vis;

    let mut has_w = false;
    let mut has_s = false;
    let mut extra_types = Vec::new();
    for param in &input.generics.params {
        match param {
            GenericParam::Lifetime(lt) => {
                if lt.lifetime.ident == "w" {
                    has_w = true;
                } else if lt.lifetime.ident == "s" {
                    has_s = true;
                }
            }
            GenericParam::Type(tp) => extra_types.push(tp.clone()),
            GenericParam::Const(_) => {}
        }
    }

    let state_ident = format_ident!("__OneEngineSystemParamState_{}", name);

    let replace_lts = |mut ty: syn::Type, w_lt: syn::Lifetime, s_lt: syn::Lifetime| -> syn::Type {
        struct LtReplacer {
            w_lt: syn::Lifetime,
            s_lt: syn::Lifetime,
        }
        impl syn::visit_mut::VisitMut for LtReplacer {
            fn visit_lifetime_mut(&mut self, i: &mut syn::Lifetime) {
                if i.ident == "w" {
                    *i = self.w_lt.clone();
                } else if i.ident == "s" {
                    *i = self.s_lt.clone();
                }
            }
        }
        use syn::visit_mut::VisitMut;
        LtReplacer { w_lt, s_lt }.visit_type_mut(&mut ty);
        ty
    };

    let static_lt: syn::Lifetime = syn::parse_quote!('static);
    let w_new_lt: syn::Lifetime = syn::parse_quote!('__w);
    let s_new_lt: syn::Lifetime = syn::parse_quote!('__s);

    let Data::Struct(data_struct) = &input.data else {
        return syn::Error::new_spanned(input, "SystemParam supports only structs")
            .to_compile_error()
            .into();
    };

    let mut state_fields = Vec::new();
    let mut init_fields = Vec::new();
    let mut get_fields = Vec::new();
    let mut apply_stmts = Vec::new();

    match &data_struct.fields {
        Fields::Named(named) => {
            for f in &named.named {
                let fname = f.ident.as_ref().unwrap();
                let static_ty = replace_lts(f.ty.clone(), static_lt.clone(), static_lt.clone());
                state_fields
                    .push(quote!(#fname: <#static_ty as ::one_engine::ecs::SystemParam>::State));
                init_fields.push(
                    quote!(#fname: <#static_ty as ::one_engine::ecs::SystemParam>::init_state(world)),
                );
                get_fields.push(quote!(
                    #fname: unsafe {
                        <#static_ty as ::one_engine::ecs::SystemParam>::get_param(
                            &mut state.#fname,
                            world,
                            change_tick,
                        )
                    }
                ));
                apply_stmts.push(quote!(
                    <#static_ty as ::one_engine::ecs::SystemParam>::apply(&mut state.#fname, world);
                ));
            }
        }
        Fields::Unnamed(unnamed) => {
            for (idx, f) in unnamed.unnamed.iter().enumerate() {
                let index = syn::Index::from(idx);
                let fname = format_ident!("f{}", idx);
                let static_ty = replace_lts(f.ty.clone(), static_lt.clone(), static_lt.clone());
                state_fields
                    .push(quote!(#fname: <#static_ty as ::one_engine::ecs::SystemParam>::State));
                init_fields.push(
                    quote!(#fname: <#static_ty as ::one_engine::ecs::SystemParam>::init_state(world)),
                );
                get_fields.push(quote!(
                    #index: unsafe {
                        <#static_ty as ::one_engine::ecs::SystemParam>::get_param(
                            &mut state.#fname,
                            world,
                            change_tick,
                        )
                    }
                ));
                apply_stmts.push(quote!(
                    <#static_ty as ::one_engine::ecs::SystemParam>::apply(&mut state.#fname, world);
                ));
            }
        }
        Fields::Unit => {}
    }

    let type_idents: Vec<_> = extra_types.iter().map(|t| &t.ident).collect();
    let mut where_preds = Vec::new();
    for tp in &extra_types {
        let id = &tp.ident;
        let bounds = &tp.bounds;
        if bounds.is_empty() {
            where_preds.push(quote!(#id: 'static + Send + Sync));
        } else {
            where_preds.push(quote!(#id: #bounds + 'static + Send + Sync));
        }
    }
    let where_toks = if where_preds.is_empty() {
        quote!()
    } else {
        quote!(where #(#where_preds),*)
    };

    let item_ty = match (has_w, has_s, type_idents.is_empty()) {
        (true, true, true) => quote!(#name<#w_new_lt, #s_new_lt>),
        (true, false, true) => quote!(#name<#w_new_lt>),
        (false, true, true) => quote!(#name<#s_new_lt>),
        (false, false, true) => quote!(#name),
        (true, true, false) => quote!(#name<#w_new_lt, #s_new_lt, #(#type_idents),*>),
        (true, false, false) => quote!(#name<#w_new_lt, #(#type_idents),*>),
        (false, true, false) => quote!(#name<#s_new_lt, #(#type_idents),*>),
        (false, false, false) => quote!(#name<#(#type_idents),*>),
    };

    let impl_hdr = match (has_w, has_s, type_idents.is_empty()) {
        (true, true, true) => quote!(impl<'w, 's> ::one_engine::ecs::SystemParam for #name<'w, 's>),
        (true, false, true) => quote!(impl<'w> ::one_engine::ecs::SystemParam for #name<'w>),
        (false, true, true) => quote!(impl<'s> ::one_engine::ecs::SystemParam for #name<'s>),
        (false, false, true) => quote!(impl ::one_engine::ecs::SystemParam for #name),
        (true, true, false) => {
            quote!(impl<'w, 's, #(#type_idents),*> ::one_engine::ecs::SystemParam for #name<'w, 's, #(#type_idents),*>)
        }
        (true, false, false) => {
            quote!(impl<'w, #(#type_idents),*> ::one_engine::ecs::SystemParam for #name<'w, #(#type_idents),*>)
        }
        (false, true, false) => {
            quote!(impl<'s, #(#type_idents),*> ::one_engine::ecs::SystemParam for #name<'s, #(#type_idents),*>)
        }
        (false, false, false) => {
            quote!(impl<#(#type_idents),*> ::one_engine::ecs::SystemParam for #name<#(#type_idents),*>)
        }
    };

    let construct_self = match &data_struct.fields {
        Fields::Named(_) => quote!(#name { #(#get_fields),* }),
        Fields::Unnamed(_) => quote!(#name { #(#get_fields),* }),
        Fields::Unit => quote!(#name),
    };

    TokenStream::from(quote! {
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        #vis struct #state_ident<#(#type_idents),*> #where_toks {
            #(#state_fields,)*
            _marker: ::core::marker::PhantomData<(#(#type_idents,)*)>,
        }

        #impl_hdr #where_toks {
            type State = #state_ident<#(#type_idents),*>;
            type Item<#w_new_lt, #s_new_lt> = #item_ty;

            fn init_state(world: &mut ::one_engine::ecs::World) -> Self::State {
                #state_ident {
                    #(#init_fields,)*
                    _marker: ::core::marker::PhantomData,
                }
            }

            unsafe fn get_param<#w_new_lt, #s_new_lt>(
                state: &#s_new_lt mut Self::State,
                world: ::one_engine::ecs::UnsafeWorldCell<#w_new_lt>,
                change_tick: ::one_engine::ecs::SystemChangeTick,
            ) -> Self::Item<#w_new_lt, #s_new_lt> {
                #construct_self
            }

            fn apply(state: &mut Self::State, world: &mut ::one_engine::ecs::World) {
                #(#apply_stmts)*
            }
        }
    })
}
