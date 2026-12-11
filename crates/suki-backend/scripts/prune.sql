-- Run daily using a restricted maintenance account after backing up.
CALL prune_expired_records();
-- Locations are deleted transactionally on delivery or cancellation.
-- Financial/order/audit and account deletion requires the operator's legal retention policy.
