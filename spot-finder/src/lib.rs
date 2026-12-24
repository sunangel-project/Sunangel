mod direction;
pub mod location;
pub mod overpass;

use std::io::Cursor;

use location::Location;
use osm_xml::{Node, OSM};
use overpass::OverpassProvider;
use serde::{Deserialize, Serialize};

// Spot
#[derive(Debug, Serialize, Deserialize)]
pub struct Spot {
    pub kind: String,
    pub loc: Location,
    pub dir: Option<f64>,
}

// Searching

fn is_bench(n: &&Node) -> bool {
    n.tags
        .iter()
        .any(|t| (t.key == "amenity" && t.val == "bench") || t.key == "bench")
}

fn direction_of_node(node: &Node) -> Option<f64> {
    node.tags
        .iter()
        .find(|tag| tag.key == "direction")
        .map(|tag| tag.val.as_str())
        .map(direction::direction_from_string)
        .inspect(|dir| {
            if let Err(err) = &dir {
                println!("Couldn't parse direction of node {node:?}, {err}")
            }
        })
        .and_then(Result::ok)
}

pub fn search_area_short_enough(
    lower_left: Location,
    upper_right: Location,
    upper_length_limit: u32,
) -> bool {
    let lower_left: geoutils::Location = lower_left.into();
    let upper_right: geoutils::Location = upper_right.into();
    lower_left
        .distance_to(&upper_right)
        .is_ok_and(|dist| dist.meters() <= upper_length_limit.into())
}

pub async fn find_spots(
    overpass_provider: &OverpassProvider,
    lower_left: &Location,
    upper_right: &Location,
) -> Result<Vec<Spot>, anyhow::Error> {
    let osm_data = overpass_provider
        .fetch_benches(lower_left, upper_right)
        .await?;
    let osm = OSM::parse(Cursor::new(osm_data))?;

    let mut spots: Vec<Spot> = osm
        .nodes
        .values()
        .filter(is_bench)
        .map(|node| Spot {
            kind: "bench".to_string(),
            loc: Location::from(node),
            dir: direction_of_node(node),
        })
        .collect();

    let center = Location::center(lower_left, upper_right);
    // f64 does not implement Ord :( sort_by_key not possible
    spots.sort_by(|a, b| {
        a.loc
            .fast_dist2(&center)
            .total_cmp(&b.loc.fast_dist2(&center))
    });

    Ok(spots)
}
