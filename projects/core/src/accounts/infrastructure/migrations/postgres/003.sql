ALTER TABLE core_permissions DROP CONSTRAINT core_permissions_permission_check;
ALTER TABLE core_permissions ADD CONSTRAINT core_permissions_permission_check CHECK(permission IN('profile.write','plans.manage','modules.manage','team.manage','portfolio.use','wms.use','finance.use'));
