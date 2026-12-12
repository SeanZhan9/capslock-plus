use capslock_plus::{mapping_fields, parse_config, validate_mapping};

pub(super) struct Mapping {
    pub(super) original: String,
    pub(super) source: String,
    pub(super) target: String,
    pub(super) removed: bool,
}

pub(super) enum Line {
    Other(String),
    Mapping(Mapping),
}

pub(super) enum Editor {
    Table(Vec<Line>),
    Text(String),
}

impl Editor {
    pub(super) fn from_config(contents: &str) -> Self {
        if parse_config(contents).is_err() {
            return Self::Text(contents.to_owned());
        }
        Self::Table(
            contents
                .split_inclusive('\n')
                .map(|raw| match mapping_fields(raw) {
                    Ok(Some((source, target))) => Line::Mapping(Mapping {
                        original: raw.to_owned(),
                        source: source.to_owned(),
                        target: target.to_owned(),
                        removed: false,
                    }),
                    _ => Line::Other(raw.to_owned()),
                })
                .collect(),
        )
    }

    pub(super) fn contents(&self) -> Result<String, String> {
        let lines = match self {
            Self::Table(lines) => lines,
            Self::Text(text) => return Ok(text.clone()),
        };
        let newline = if lines.iter().any(|line| match line {
            Line::Other(text) => text.ends_with("\r\n"),
            Line::Mapping(row) => row.original.ends_with("\r\n"),
        }) {
            "\r\n"
        } else {
            "\n"
        };
        let mut contents = String::new();
        let mut row_number = 0;
        for line in lines {
            let row = match line {
                Line::Other(text) => {
                    contents.push_str(text);
                    continue;
                }
                Line::Mapping(row) if row.removed => continue,
                Line::Mapping(row) => row,
            };
            row_number += 1;
            validate_mapping(&row.source, &row.target)
                .map_err(|err| format!("第 {row_number} 条映射，{err}"))?;
            if mapping_fields(&row.original) == Ok(Some((&row.source, &row.target))) {
                contents.push_str(&row.original);
                continue;
            }
            if !contents.is_empty() && !contents.ends_with('\n') {
                contents.push_str(newline);
            }
            contents.push_str(&format!("{} = {}", row.source.trim(), row.target.trim()));
            if let Some((_, comment)) = row.original.split_once('#') {
                contents.push_str(" #");
                contents.push_str(comment.trim_end_matches(['\r', '\n']));
            }
            if row.original.is_empty() || row.original.ends_with('\n') {
                contents.push_str(newline);
            }
        }
        Ok(contents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_labels_are_preserved_as_text_outside_the_key_table() {
        let original =
            "tray.tooltip = 自定义提示 # 保留\r\n[mappings]\r\nU = left\r\ntray.exit = 退出";
        let mut editor = Editor::from_config(original);
        let Editor::Table(lines) = &mut editor else {
            panic!()
        };
        assert!(matches!(lines[0], Line::Other(_)));
        assert!(matches!(lines[3], Line::Other(_)));
        let Line::Mapping(row) = &mut lines[2] else {
            panic!()
        };
        row.target = "Right".into();
        assert_eq!(
            editor.contents().unwrap(),
            original.replace("left", "Right")
        );
    }

    #[test]
    fn preserves_existing_lines_and_comments_when_editing() {
        let original = "# keep me\r\n[mappings]\r\nj=DOWN # J mapping\r\nk = VK_UP";
        let mut editor = Editor::from_config(original);
        assert_eq!(editor.contents().unwrap(), original);
        let Editor::Table(lines) = &mut editor else {
            panic!("expected a mapping table");
        };
        let Line::Mapping(row) = &mut lines[2] else {
            panic!("expected the first mapping");
        };
        row.target = String::from("Left");
        lines.push(Line::Mapping(Mapping {
            original: String::new(),
            source: "l".into(),
            target: "right".into(),
            removed: false,
        }));
        assert_eq!(
            editor.contents().unwrap(),
            "# keep me\r\n[mappings]\r\nj = Left # J mapping\r\nk = VK_UP\r\nl = right\r\n"
        );
    }

    #[test]
    fn rejects_invalid_rows_and_keeps_invalid_files_editable() {
        let Editor::Text(text) = Editor::from_config("j = unknown") else {
            panic!("expected text repair mode");
        };
        assert_eq!(Editor::Text(text).contents().unwrap(), "j = unknown");
        let mut editor = Editor::from_config("j = down");
        let Editor::Table(lines) = &mut editor else {
            panic!("expected a mapping table");
        };
        let Line::Mapping(row) = &mut lines[0] else {
            panic!("expected a mapping");
        };
        row.target = "down\nk = up".into();
        assert!(editor.contents().is_err());
    }
}
