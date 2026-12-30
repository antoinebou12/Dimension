use algorithms::graphs::Graph;
use algorithms::graphs::components::strong;
use algorithms::graphs::country::{Country, FAST};
use algorithms::statistic::Pcg32;

#[test]
fn every_place_can_be_reached() {
    for (rows, seed) in [(2, 1), (3, 2), (10, 3), (25, 4)] {
        let country = Country::new(rows, &mut Pcg32::new(seed));
        let count = 2 * rows * rows;
        assert_eq!(country.places.len(), count);
        let inside = |&[x, y]: &[f64; 2]| (0.0..2.0).contains(&x) && (0.0..1.0).contains(&y);
        assert!(country.places.iter().all(inside));
        assert!(strong(&country.graph()).iter().all(|&part| part == 0));
        // No bridge and no tunnel: such a net has fewer than three roads for each place.
        assert!(country.roads.len() < 3 * count);
    }
}

#[test]
fn highways_connect_all_cities() {
    let country = Country::new(20, &mut Pcg32::new(5));
    let mut highways = Graph::new(country.places.len());
    for road in country.roads.iter().filter(|road| road.fast) {
        highways.add_both(road.ends[0], road.ends[1], 1.0);
    }
    let on_one: Vec<_> = (0..highways.len())
        .filter(|&place| !highways.links(place).is_empty())
        .collect();
    assert!((50..400).contains(&on_one.len()), "{}", on_one.len());
    let parts = strong(&highways);
    assert!(on_one.iter().all(|&place| parts[place] == parts[on_one[0]]));

    // They are faster than the straight line through villages.
    let graph = country.graph();
    for road in &country.roads {
        let [a, b] = road.ends.map(|end| country.places[end]);
        let length = (a[0] - b[0]).hypot(a[1] - b[1]);
        let mut links = graph.links(road.ends[0]).iter();
        let link = links.find(|link| link.to == road.ends[1]).unwrap();
        let speed = if road.fast { FAST } else { 1.0 };
        assert!((link.weight * speed - length).abs() < 1e-12);
    }
}
