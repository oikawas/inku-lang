use inku_score::Score;
use serde_json::json;

#[test]
fn shared_anchors_and_owned_transforms_report_the_first_prior_group() {
    let group = |anchor, transform| {
        json!({
            "start":0,"end":0,"layout":"overlap","at":{"region":[0.0,0.0,1.0,1.0]},
            "members":[{"start":0,"end":0,"anchor_indices":[anchor],"transform_group_indices":[transform]}]
        })
    };
    let score = |groups| -> Score {
        serde_json::from_value(json!({
            "version":"0.9.0","instructions":[],
            "anchors":[{"position":[0.1,0.1]},{"position":[0.2,0.2]}],
            "transform_groups":[{"start":0,"end":0,"rotation_degrees":0.0},
                                {"start":0,"end":0,"rotation_degrees":0.0}],
            "placement_groups":groups
        }))
        .unwrap()
    };
    assert_eq!(
        score(vec![group(0, 0), group(0, 1)]).validate_placement_groups(),
        Err("placement groups cannot share anchors")
    );
    assert_eq!(
        score(vec![group(0, 0), group(1, 0)]).validate_placement_groups(),
        Err("placement groups cannot share owned transforms")
    );
    assert_eq!(
        score(vec![group(0, 0), group(1, 1), group(1, 0)]).validate_placement_groups(),
        Err("placement groups cannot share owned transforms")
    );
    assert_eq!(
        score(vec![group(0, 0), group(1, 1), group(0, 1)]).validate_placement_groups(),
        Err("placement groups cannot share anchors")
    );
}
