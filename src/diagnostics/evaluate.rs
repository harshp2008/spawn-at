//! Judging the final geometry of a window against what was asked for.

use super::*;
use spawn_at_core::geometry::{calculate_rect_from_placement, Area, PlacementParams, Rect};

/// Evaluates a window's final placed geometry against the desired placement parameters,
/// returning the appropriate diagnostics.
pub fn evaluate_placement_diagnostics_for_action(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
    is_transform: bool,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();

    let has_move = params.pos.is_some() || params.anchor.is_some();
    if !has_move {
        let size_differs = params
            .size
            .is_some_and(|req| req.0 != actual_rect.width || req.1 != actual_rect.height);

        if size_differs {
            let requested = params.size.unwrap();
            let is_raised = size_raised
                || min_size.is_some()
                || actual_rect.width > requested.0
                || actual_rect.height > requested.1;
            if is_raised {
                diags.push(Diagnostic::SizeRaisedToMinimum {
                    requested,
                    minimum: min_size.or(Some((actual_rect.width, actual_rect.height))),
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            } else {
                diags.push(Diagnostic::FinalSizeDiffers {
                    requested,
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            }
        } else {
            diags.push(Diagnostic::PlacedSuccess {
                pos: (actual_rect.x, actual_rect.y),
                size: (actual_rect.width, actual_rect.height),
                is_transform,
                requested: RequestedPlacement::from_params(params),
            });
        }
        return diags;
    }

    // The expected position must be computed with the ACTUAL final size and the same clamp/anchor/area
    let mut params_for_actual = params.clone();
    params_for_actual.size = Some((actual_rect.width, actual_rect.height));
    let expected_for_actual =
        calculate_rect_from_placement(&params_for_actual, actual_rect.width, actual_rect.height);

    let is_maximized_like = params.area != Some(Area::Unbounded)
        && params.workarea.width > 0
        && params.workarea.height > 0
        && actual_rect.width >= params.workarea.width
        && actual_rect.height >= params.workarea.height;
    let requested_is_maximized = params.area != Some(Area::Unbounded)
        && params.workarea.width > 0
        && params.workarea.height > 0
        && params
            .size
            .is_some_and(|(w, h)| w >= params.workarea.width && h >= params.workarea.height);

    let pos_reached = (!is_maximized_like || requested_is_maximized)
        && (actual_rect.x - expected_for_actual.x).abs() <= 1
        && (actual_rect.y - expected_for_actual.y).abs() <= 1;

    if pos_reached {
        // When explicit `--pos` or `--anchor` was requested and clamp altered the coordinates:
        if params.clamp {
            let mut params_unclamped = params_for_actual.clone();
            params_unclamped.clamp = false;
            let unclamped_for_actual = calculate_rect_from_placement(
                &params_unclamped,
                actual_rect.width,
                actual_rect.height,
            );
            if unclamped_for_actual.x != expected_for_actual.x
                || unclamped_for_actual.y != expected_for_actual.y
            {
                diags.push(Diagnostic::PositionNotReached {
                    actual_pos: (actual_rect.x, actual_rect.y),
                    actual_size: (actual_rect.width, actual_rect.height),
                    expected_pos: (unclamped_for_actual.x, unclamped_for_actual.y),
                    requested_size: params.size,
                    clamped_to_workarea: true,
                    area: params.area,
                    is_transform,
                    workarea: params.workarea,
                });
                return diags;
            }
        }

        let size_differs = params
            .size
            .is_some_and(|req| req.0 != actual_rect.width || req.1 != actual_rect.height);

        if size_differs {
            let requested = params.size.unwrap();
            let is_raised = size_raised
                || min_size.is_some()
                || actual_rect.width > requested.0
                || actual_rect.height > requested.1;
            if is_raised {
                diags.push(Diagnostic::SizeRaisedToMinimum {
                    requested,
                    minimum: min_size.or(Some((actual_rect.width, actual_rect.height))),
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            } else {
                diags.push(Diagnostic::FinalSizeDiffers {
                    requested,
                    actual: (actual_rect.width, actual_rect.height),
                    placed_pos: (actual_rect.x, actual_rect.y),
                });
            }
        } else {
            diags.push(Diagnostic::PlacedSuccess {
                pos: (actual_rect.x, actual_rect.y),
                size: (actual_rect.width, actual_rect.height),
                is_transform,
                requested: RequestedPlacement::from_params(params),
            });
        }
    } else {
        // Position was not reached (real mismatch)
        let is_off_screen = !params.clamp
            && params.area != Some(Area::Unbounded)
            && (actual_rect.x < params.workarea.x || actual_rect.y < params.workarea.y);
        if is_off_screen {
            diags.push(Diagnostic::OffScreenUnclamped {
                actual_pos: (actual_rect.x, actual_rect.y),
                actual_size: (actual_rect.width, actual_rect.height),
            });
        } else {
            let expected_pos = (expected_for_actual.x, expected_for_actual.y);
            diags.push(Diagnostic::PositionNotReached {
                actual_pos: (actual_rect.x, actual_rect.y),
                actual_size: (actual_rect.width, actual_rect.height),
                expected_pos,
                requested_size: params.size,
                clamped_to_workarea: false,
                area: params.area,
                is_transform,
                workarea: params.workarea,
            });
        }
    }

    diags
}

/// Evaluates a window's final placed geometry against the desired placement parameters.
#[cfg(test)]
pub fn evaluate_placement_diagnostics(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
) -> Vec<Diagnostic> {
    evaluate_placement_diagnostics_for_action(params, actual_rect, min_size, size_raised, false)
}

/// Unified entrypoint called by `spawn` after applying placement.
pub fn verify_and_report_placement(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
) {
    let diags = evaluate_placement_diagnostics_for_action(
        params,
        actual_rect,
        min_size,
        size_raised,
        false,
    );
    for diag in diags {
        render_diagnostic(&diag);
    }
}

/// Unified entrypoint called by `transform` after applying placement.
pub fn verify_and_report_transform(
    params: &PlacementParams,
    actual_rect: Rect,
    min_size: Option<(u32, u32)>,
    size_raised: bool,
) {
    let diags =
        evaluate_placement_diagnostics_for_action(params, actual_rect, min_size, size_raised, true);
    for diag in diags {
        render_diagnostic(&diag);
    }
}
