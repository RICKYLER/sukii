-- Persist ingress authentication throttles across API restarts and replicas.
-- Store only a one-way hash of the client IP; never persist raw network addresses.
CREATE TABLE ingress_attempts (
    ip_hash CHAR(64) CHARACTER SET ascii COLLATE ascii_bin PRIMARY KEY,
    attempts INT UNSIGNED NOT NULL,
    reset_at BIGINT NOT NULL,
    INDEX(reset_at)
) ENGINE=InnoDB;
