CREATE TABLE portfolio_templates (
    id TEXT PRIMARY KEY,
    data TEXT NOT NULL,
    created_at BIGINT GENERATED ALWAYS AS IDENTITY
);
CREATE TABLE portfolio_template_pages (
    template TEXT NOT NULL REFERENCES portfolio_templates(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    slug TEXT NOT NULL,
    data TEXT NOT NULL,
    PRIMARY KEY(template,id),
    UNIQUE(template,slug)
);
CREATE TABLE portfolio_template_values (
    account TEXT NOT NULL,
    template TEXT NOT NULL REFERENCES portfolio_templates(id) ON DELETE CASCADE,
    data TEXT NOT NULL,
    PRIMARY KEY(account,template)
);
CREATE TABLE portfolio_template_selection (
    account TEXT PRIMARY KEY,
    template TEXT NOT NULL REFERENCES portfolio_templates(id) ON DELETE CASCADE
);
CREATE INDEX portfolio_template_selection_design ON portfolio_template_selection(template,account);
