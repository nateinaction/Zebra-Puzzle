//! Tile art: emoji, or a shape in a color.

use leptos::either::{Either, EitherOf4};
use leptos::prelude::*;
use zebra_core::grid::Tile;
use zebra_core::tiles::{Art, Color, Family, Shape};

/// Draws a tile's art. Decorative: the tile's name carries the meaning.
#[must_use]
pub fn art_view(art: &Art) -> impl IntoView {
    match art {
        Art::Emoji(glyph) => {
            Either::Left(view! { <span class="emoji" aria-hidden="true">{glyph.clone()}</span> })
        }
        Art::Shape(shape, color) => Either::Right(shape_view(*shape, *color)),
    }
}

/// Draws the art for `tile` from `families`, or nothing if out of bounds.
#[must_use]
pub fn tile_art(families: StoredValue<Vec<Family>>, tile: Tile) -> impl IntoView {
    families.with_value(|f| {
        f.get(usize::from(tile.category))
            .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
            .map(|d| art_view(&d.art))
    })
}

fn shape_view(shape: Shape, color: Color) -> impl IntoView {
    let class = shape_class(color);
    let body = match shape {
        Shape::Circle => EitherOf4::A(view! { <circle cx="12" cy="12" r="9" /> }),
        Shape::Square => EitherOf4::B(view! { <rect x="3" y="3" width="18" height="18" /> }),
        Shape::Semicircle => {
            EitherOf4::D(view! { <path d="M1.5,17.5 A10.5,10.5 0 0 1 22.5,17.5 Z" /> })
        }
        polygon => {
            let points = match polygon {
                Shape::Triangle => "12,3 21,20 3,20",
                Shape::Diamond => "12,2 22,12 12,22 2,12",
                Shape::Pentagon => "12,2 22,9.5 18.5,21 5.5,21 2,9.5",
                Shape::Hexagon => "7,3 17,3 22,12 17,21 7,21 2,12",
                Shape::Star => {
                    "12,2 14.9,8.6 22,9.3 16.6,14 18.2,21 12,17.3 5.8,21 7.4,14 2,9.3 9.1,8.6"
                }
                Shape::Cross => "9,2 15,2 15,9 22,9 22,15 15,15 15,22 9,22 9,15 2,15 2,9 9,9",
                Shape::Circle | Shape::Square | Shape::Semicircle => "",
            };
            EitherOf4::C(view! { <polygon points=points /> })
        }
    };
    view! { <svg class=class viewBox="0 0 24 24" aria-hidden="true">{body}</svg> }
}

const fn shape_class(color: Color) -> &'static str {
    match color {
        Color::Red => "shape red",
        Color::Blue => "shape blue",
        Color::Green => "shape green",
        Color::Orange => "shape orange",
        Color::Purple => "shape purple",
        Color::Yellow => "shape yellow",
    }
}

#[cfg(test)]
mod tests {
    use super::shape_class;
    use zebra_core::tiles::Color;

    #[test]
    fn shape_classes_follow_color_ids() {
        for color in Color::ALL {
            assert_eq!(shape_class(color).strip_prefix("shape "), Some(color.id()));
        }
    }
}
