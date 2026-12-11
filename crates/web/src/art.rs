//! Tile art: emoji, or a shape in a color.

use leptos::prelude::*;
use zebra_core::tiles::{Art, Color, Shape};

/// Draws a tile's art. Decorative: the tile's name carries the meaning.
#[must_use]
pub fn art_view(art: &Art) -> AnyView {
    match art {
        Art::Emoji(glyph) => {
            view! { <span class="emoji" aria-hidden="true">{glyph.clone()}</span> }.into_any()
        }
        Art::Shape(shape, color) => shape_view(*shape, *color),
    }
}

fn shape_view(shape: Shape, color: Color) -> AnyView {
    let class = format!("shape {}", color_class(color));
    let body = match shape {
        Shape::Circle => view! { <circle cx="12" cy="12" r="9" /> }.into_any(),
        Shape::Square => view! { <rect x="3" y="3" width="18" height="18" /> }.into_any(),
        Shape::Triangle => view! { <polygon points="12,3 21,20 3,20" /> }.into_any(),
        Shape::Diamond => view! { <polygon points="12,2 22,12 12,22 2,12" /> }.into_any(),
        Shape::Pentagon => {
            view! { <polygon points="12,2 22,9.5 18.5,21 5.5,21 2,9.5" /> }.into_any()
        }
        Shape::Hexagon => view! { <polygon points="7,3 17,3 22,12 17,21 7,21 2,12" /> }.into_any(),
        Shape::Star => view! {
            <polygon points="12,2 14.9,8.6 22,9.3 16.6,14 18.2,21 12,17.3 5.8,21 7.4,14 2,9.3 9.1,8.6" />
        }
        .into_any(),
        Shape::Cross => view! {
            <polygon points="9,2 15,2 15,9 22,9 22,15 15,15 15,22 9,22 9,15 2,15 2,9 9,9" />
        }
        .into_any(),
    };
    view! { <svg class=class viewBox="0 0 24 24" aria-hidden="true">{body}</svg> }.into_any()
}

const fn color_class(color: Color) -> &'static str {
    match color {
        Color::Red => "red",
        Color::Blue => "blue",
        Color::Green => "green",
        Color::Orange => "orange",
        Color::Purple => "purple",
        Color::Yellow => "yellow",
    }
}
