// SPDX-FileCopyrightText: 2023 2023 Kerstin Humm <mail@erictapen.name>
//
// SPDX-License-Identifier: GPL-3.0-or-later

use indicatif::ProgressStyle;

/// Our progress bar template.
pub fn progress_style() -> ProgressStyle {
    ProgressStyle::with_template("[{elapsed}/{eta}] {wide_bar} {per_sec} {human_pos}/{human_len}")
        .unwrap()
}
