use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::{
    braced,
    parse::{ParseStream, Parser},
    token::Brace,
    Expr, Pat, Result, Token,
};

#[proc_macro]
pub fn view(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    (|input: ParseStream| element(input, true))
        .parse(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn element(input: ParseStream, root: bool) -> Result<TokenStream> {
    let expr = Expr::parse_without_eager_brace(input)?;
    if !input.peek(Brace) {
        if !root || input.peek(Token![;]) {
            input.parse::<Token![;]>()?;
        }
        return Ok(if root {
            quote!(::erosion_ui::declarative::Root::finish(#expr))
        } else {
            quote!(#expr)
        });
    }
    let body;
    braced!(body in input);
    let dest = Ident::new("view_children", Span::mixed_site());
    let mut children = TokenStream::new();
    let toolbar = Ident::new("view_toolbar", Span::mixed_site());
    let mut has_toolbar = false;
    while !body.is_empty() {
        if root
            && body.peek(syn::Ident)
            && body.fork().parse::<Ident>()? == "toolbar"
            && body.peek2(Brace)
        {
            if has_toolbar {
                return Err(body.error("duplicate toolbar section"));
            }
            body.parse::<Ident>()?;
            has_toolbar = true;
            let items = block(&body, &toolbar)?;
            children.extend(quote!({ #items }));
        } else {
            children.extend(statement(&body, &dest)?);
        }
    }
    if input.peek(Token![;]) {
        input.parse::<Token![;]>()?;
    }
    if has_toolbar {
        let screen = Ident::new("view_root", Span::mixed_site());
        Ok(quote!({
            let #screen = #expr;
            let mut #dest = Vec::new();
            let mut #toolbar = Vec::new();
            #children
            #screen.with_children(#dest).with_toolbar(#toolbar)
        }))
    } else {
        Ok(quote!((#expr).with_children({ let mut #dest = Vec::new(); #children #dest })))
    }
}

fn block(input: ParseStream, dest: &Ident) -> Result<TokenStream> {
    let body;
    braced!(body in input);
    let mut output = TokenStream::new();
    while !body.is_empty() {
        output.extend(statement(&body, dest)?);
    }
    Ok(output)
}

fn statement(input: ParseStream, dest: &Ident) -> Result<TokenStream> {
    if input.peek(Token![if]) {
        input.parse::<Token![if]>()?;
        let cond = Expr::parse_without_eager_brace(input)?;
        let body = block(input, dest)?;
        let alternative = if input.peek(Token![else]) {
            input.parse::<Token![else]>()?;
            if input.peek(Token![if]) {
                let branch = statement(input, dest)?;
                quote!(else #branch)
            } else {
                let branch = block(input, dest)?;
                quote!(else { #branch })
            }
        } else {
            TokenStream::new()
        };
        Ok(quote!(if #cond { #body } #alternative))
    } else if input.peek(Token![for]) {
        input.parse::<Token![for]>()?;
        let pat = Pat::parse_multi(input)?;
        input.parse::<Token![in]>()?;
        let iter = Expr::parse_without_eager_brace(input)?;
        let body = block(input, dest)?;
        Ok(quote!(for #pat in #iter { #body }))
    } else if input.peek(Token![match]) {
        input.parse::<Token![match]>()?;
        let expr = Expr::parse_without_eager_brace(input)?;
        let arms;
        braced!(arms in input);
        let mut out = TokenStream::new();
        while !arms.is_empty() {
            let pat = Pat::parse_multi_with_leading_vert(&arms)?;
            let guard = if arms.peek(Token![if]) {
                arms.parse::<Token![if]>()?;
                let expr: Expr = arms.parse()?;
                quote!(if #expr)
            } else {
                TokenStream::new()
            };
            arms.parse::<Token![=>]>()?;
            let body = block(&arms, dest)?;
            out.extend(quote!(#pat #guard => { #body },));
            if arms.peek(Token![,]) {
                arms.parse::<Token![,]>()?;
            }
        }
        Ok(quote!(match #expr { #out }))
    } else if input.peek(Token![let]) {
        input.parse::<Token![let]>()?;
        let pat = Pat::parse_single(input)?;
        let mut check = ImmutablePattern(None);
        syn::visit::Visit::visit_pat(&mut check, &pat);
        if let Some(error) = check.0 {
            return Err(error);
        }
        let ty = if input.peek(Token![:]) {
            input.parse::<Token![:]>()?;
            let ty: syn::Type = input.parse()?;
            quote!(: #ty)
        } else {
            TokenStream::new()
        };
        input.parse::<Token![=]>()?;
        let value: Expr = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(quote!(let #pat #ty = #value;))
    } else {
        let child = element(input, false)?;
        Ok(quote!(::erosion_ui::declarative::Append::append(#child, &mut #dest);))
    }
}

struct ImmutablePattern(Option<syn::Error>);
impl<'ast> syn::visit::Visit<'ast> for ImmutablePattern {
    fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
        if let Some(token) = pat.mutability {
            self.0 = Some(syn::Error::new(
                token.span,
                "view bindings must be immutable",
            ));
        }
        syn::visit::visit_pat_ident(self, pat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn error(source: &str) -> String {
        (|input: ParseStream| element(input, true))
            .parse_str(source)
            .unwrap_err()
            .to_string()
    }
    #[test]
    fn reports_invalid_child_at_its_source() {
        assert!(error("row(\"r\"){ let (a, mut b) = pair; }").contains("immutable"));
        assert!(error("row(\"r\"){ component() another(); }").contains("expected `;`"));
        assert!(error("screen(){ toolbar {} toolbar {} }").contains("duplicate toolbar"));
    }
}
