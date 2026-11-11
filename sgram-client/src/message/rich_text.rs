use sgram_tl_types as tl;

/// A builder to construct rich text messages with entities without parsing HTML/Markdown.
#[derive(Clone, Default)]
pub struct RichTextBuilder {
    pub(crate) text: String,
    pub(crate) entities: Vec<tl::enums::MessageEntity>,
}

impl RichTextBuilder {
    /// Creates a new empty rich text builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends plain text.
    pub fn text(mut self, text: &str) -> Self {
        self.text.push_str(text);
        self
    }

    /// Appends bold text.
    pub fn bold(mut self, text: &str) -> Self {
        let offset = self.text.chars().count() as i32;
        let length = text.chars().count() as i32;
        self.text.push_str(text);
        self.entities.push(tl::enums::MessageEntity::Bold(
            tl::types::MessageEntityBold { offset, length },
        ));
        self
    }

    /// Appends italic text.
    pub fn italic(mut self, text: &str) -> Self {
        let offset = self.text.chars().count() as i32;
        let length = text.chars().count() as i32;
        self.text.push_str(text);
        self.entities.push(tl::enums::MessageEntity::Italic(
            tl::types::MessageEntityItalic { offset, length },
        ));
        self
    }

    /// Appends spoiler text.
    pub fn spoiler(mut self, text: &str) -> Self {
        let offset = self.text.chars().count() as i32;
        let length = text.chars().count() as i32;
        self.text.push_str(text);
        self.entities.push(tl::enums::MessageEntity::Spoiler(
            tl::types::MessageEntitySpoiler { offset, length },
        ));
        self
    }

    /// Appends an expandable blockquote.
    pub fn expandable_blockquote(mut self, text: &str) -> Self {
        let offset = self.text.chars().count() as i32;
        let length = text.chars().count() as i32;
        self.text.push_str(text);
        self.entities.push(tl::enums::MessageEntity::Blockquote(
            tl::types::MessageEntityBlockquote {
                offset,
                length,
                collapsed: true,
            },
        ));
        self
    }

    /// Build the text and entities into a tuple.
    pub fn build(self) -> (String, Vec<tl::enums::MessageEntity>) {
        (self.text, self.entities)
    }
}
