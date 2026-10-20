CREATE UNIQUE INDEX portfolio_template_one_item_detail ON portfolio_template_pages(template) WHERE info->>'item_detail'='true';
