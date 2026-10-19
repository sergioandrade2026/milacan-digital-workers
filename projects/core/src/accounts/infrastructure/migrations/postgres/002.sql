CREATE UNIQUE INDEX core_accounts_document_unique ON core_accounts(replace(replace(replace(replace(document,'.',''),'-',''),'/',''),' ','')) WHERE document<>'';
