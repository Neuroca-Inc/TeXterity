use ratex_types::display_item::{DisplayItem, DisplayList};
use tutor_latex::NodeId;

use crate::model::PedagogicalRegion;

/// Some font runs apply kerning across adjacent literal symbols. Any inserted
/// TeX style/color boundary would change that geometry, so identity cannot be
/// transported by tagging the individual character. In that narrow case,
/// align the exact tutor leaf with a unique canonical glyph code already
/// owned by one of its ancestors. No geometry is inferred or altered;
/// ambiguous candidates remain deliberately unmapped.
pub(super) fn map_unambiguous_glyphs(
    source: &str,
    canonical: &DisplayList,
    regions: &[PedagogicalRegion],
    owners: &mut [Option<NodeId>],
) {
    let mut order = (0..regions.len()).collect::<Vec<_>>();
    order.sort_by_key(|&index| {
        let region = &regions[index];
        (
            std::cmp::Reverse(region.depth),
            region.render_span.start,
            region.node_id,
        )
    });
    for index in order {
        let region = &regions[index];
        if owners.contains(&Some(region.node_id)) {
            continue;
        }
        let Some(fragment) = source.get(region.render_span.start..region.render_span.end) else {
            continue;
        };
        let Some(glyph_code) = literal_glyph_code(fragment) else {
            continue;
        };
        let mut candidates = canonical
            .items
            .iter()
            .zip(owners.iter())
            .enumerate()
            .filter_map(|(item_index, (item, owner))| {
                let DisplayItem::GlyphPath { char_code, .. } = item else {
                    return None;
                };
                if *char_code != glyph_code {
                    return None;
                }
                match owner {
                    None => Some(item_index),
                    Some(owner)
                        if *owner != region.node_id
                            && super::is_descendant_of(region.node_id, *owner, regions) =>
                    {
                        Some(item_index)
                    }
                    _ => None,
                }
            });
        let Some(item_index) = candidates.next() else {
            continue;
        };
        if candidates.next().is_none() {
            owners[item_index] = Some(region.node_id);
        }
    }
}

fn literal_glyph_code(fragment: &str) -> Option<u32> {
    match fragment {
        // TeX's ASCII vertical bar is normalized to the mathematical divides
        // glyph by the RaTeX font table, including after `\middle`.
        "|" => Some(u32::from('\u{2223}')),
        "'" => Some(u32::from('\u{2032}')),
        "''" => Some(u32::from('\u{2033}')),
        "'''" => Some(u32::from('\u{2034}')),
        "''''" => Some(u32::from('\u{2057}')),
        _ => {
            let mut characters = fragment.chars();
            let character = characters.next()?;
            (characters.next().is_none() && !character.is_whitespace() && character != '\\')
                .then_some(u32::from(character))
        }
    }
}
