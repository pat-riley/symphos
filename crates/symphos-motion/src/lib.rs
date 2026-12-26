//! Generate typed clip interpolation inside each settings module, including private fields.
//! Integers, selectors, routes and assets always keep the target value.
use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Type, parse_macro_input};

#[proc_macro_derive(ClipMotion)]
pub fn derive(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = input.ident;
    let body = match input.data {
        Data::Struct(s) => {
            let fields = s.fields.iter().filter_map(|f| {
                let id = f.ident.as_ref()?;
                let camera = matches!(id.to_string().as_str(), "yaw"|"elevation"|"roll"|"pitch"|"zoom"|"pan"|"pan_x"|"pan_y"|"camera_distance"|"field_of_view"|"fov"|"camera"|"camera_motion"|"orbit_speed");
                let angle = matches!(id.to_string().as_str(), "yaw"|"roll"|"elevation");
                let mut ty = &f.ty;
                while let Type::Group(g) = ty { ty = &g.elem; }
                if matches!(ty, Type::Array(_)) && id=="layers" {
                    return Some(quote!(for (to, old) in self.#id.iter_mut().zip(&from.#id) { to.blend_from(old, blend); }));
                }
                let Type::Path(path) = ty else {return None};
                let kind = path.path.segments.last()?.ident.to_string();
                match kind.as_str() {
                    "f32" => Some(quote!(blend.scalar(&mut self.#id,from.#id,#camera,#angle);)),
                    "Vec2" => Some(quote!{
                        blend.scalar(&mut self.#id.x,from.#id.x,#camera,false);
                        blend.scalar(&mut self.#id.y,from.#id.y,#camera,false);
                    }),
                    "Settings"|"FrequencySettings"|"TunnelMotion"|"Sections"|"CylinderGeometry"|"Framing"|"BandResponse"|"Appearance"|"Texture"|"Bloom" =>
                        Some(quote!(self.#id.blend_from(&from.#id,blend.nested(#camera));)),
                    _ => None,
                }
            });
            quote!(#(#fields)*)
        }
        Data::Enum(e) => {
            let arms = e
                .variants
                .iter()
                .filter(|v| v.ident != "Milkdrop" && v.ident != "External")
                .map(|v| {
                    let id = &v.ident;
                    quote!((Self::#id(to),Self::#id(old)) => to.blend_from(old,blend),)
                });
            quote!(match (self,from) { #(#arms)* _=>{} })
        }
        _ => panic!("expected a settings struct or enum"),
    };
    quote! {
        impl crate::modules::clip_motion::ClipMotion for #name {
            fn blend_from(&mut self,from:&Self,blend:crate::modules::clip_motion::Blend){
                #body
            }
        }
    }
    .into()
}
