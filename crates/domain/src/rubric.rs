//! Rubric aggregation: criteria have a max score and a weight; a review gives
//! each criterion an integer score in `0..=max`. The aggregate is a weighted
//! mean of `score / max`, in `0.0..=1.0`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Criterion {
    pub id: i64,
    pub max_score: i32,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RubricError {
    /// A criterion of the rubric has no score.
    Missing(i64),
    /// A score is outside `0..=max`.
    OutOfRange {
        criterion: i64,
        score: i32,
        max: i32,
    },
    /// A score refers to a criterion that is not part of the rubric.
    Unknown(i64),
    /// The rubric has no usable criteria (no positive weight / max).
    Empty,
}

/// Validate scores against the rubric and return the weighted aggregate in 0..=1.
pub fn aggregate(criteria: &[Criterion], scores: &[(i64, i32)]) -> Result<f64, RubricError> {
    for (id, _) in scores {
        if !criteria.iter().any(|c| c.id == *id) {
            return Err(RubricError::Unknown(*id));
        }
    }
    let mut num = 0.0;
    let mut den = 0.0;
    for c in criteria {
        let s = scores
            .iter()
            .find(|(id, _)| *id == c.id)
            .map(|(_, s)| *s)
            .ok_or(RubricError::Missing(c.id))?;
        if s < 0 || s > c.max_score {
            return Err(RubricError::OutOfRange {
                criterion: c.id,
                score: s,
                max: c.max_score,
            });
        }
        if c.max_score <= 0 || c.weight <= 0.0 {
            continue;
        }
        num += c.weight * (s as f64 / c.max_score as f64);
        den += c.weight;
    }
    if den <= 0.0 {
        return Err(RubricError::Empty);
    }
    Ok(num / den)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crit() -> Vec<Criterion> {
        vec![
            Criterion {
                id: 1,
                max_score: 5,
                weight: 2.0,
            },
            Criterion {
                id: 2,
                max_score: 10,
                weight: 1.0,
            },
        ]
    }

    #[test]
    fn full_marks_is_one() {
        assert_eq!(aggregate(&crit(), &[(1, 5), (2, 10)]).unwrap(), 1.0);
    }

    #[test]
    fn weighted_mean() {
        // (2*0.6 + 1*0.5) / 3 = 0.5666..
        let v = aggregate(&crit(), &[(1, 3), (2, 5)]).unwrap();
        assert!((v - 1.7 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn missing_score_rejected() {
        assert_eq!(aggregate(&crit(), &[(1, 3)]), Err(RubricError::Missing(2)));
    }

    #[test]
    fn out_of_range_rejected() {
        assert!(matches!(
            aggregate(&crit(), &[(1, 6), (2, 1)]),
            Err(RubricError::OutOfRange { criterion: 1, .. })
        ));
        assert!(matches!(
            aggregate(&crit(), &[(1, -1), (2, 1)]),
            Err(RubricError::OutOfRange { .. })
        ));
    }

    #[test]
    fn unknown_criterion_rejected() {
        assert_eq!(
            aggregate(&crit(), &[(1, 1), (2, 1), (9, 1)]),
            Err(RubricError::Unknown(9))
        );
    }

    #[test]
    fn empty_rubric_rejected() {
        assert_eq!(aggregate(&[], &[]), Err(RubricError::Empty));
        let zero = vec![Criterion {
            id: 1,
            max_score: 5,
            weight: 0.0,
        }];
        assert_eq!(aggregate(&zero, &[(1, 2)]), Err(RubricError::Empty));
    }
}
