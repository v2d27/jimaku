//! Families that can write Vietnamese, asked from the font files themselves.

use fontique::{Collection, CollectionOptions, SourceCache};

pub fn fonts() -> Vec<String> {
    let (mut all, mut files) = (Collection::new(CollectionOptions::default()), SourceCache::default());
    let names: Vec<String> = all.family_names().map(str::to_string).collect();
    let can = |family: fontique::FamilyInfo, files: &mut SourceCache| {
        let font = family.default_font()?;
        let data = font.load(Some(files))?;
        let letters = font.charmap_index().charmap(data.as_ref())?;
        Some("ạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹđơưĂÂĐÊÔƠƯ".chars().all(|c| letters.map(c).is_some_and(|g| g != 0)))
    };
    let mut out = vec![];
    for name in names {
        if all.family_by_name(&name).and_then(|f| can(f, &mut files)) == Some(true) {
            out.push(name);
        }
        // The files are big, and each is needed once.
        files.prune(0, true);
    }
    out
}
