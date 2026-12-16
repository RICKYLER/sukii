ALTER TABLE users
    ADD COLUMN google_sub VARCHAR(255) NULL UNIQUE AFTER password_hash,
    ADD COLUMN email_verified BOOLEAN NOT NULL DEFAULT FALSE AFTER google_sub;

CREATE TABLE password_resets (
    token_hash CHAR(64) PRIMARY KEY,
    user_id CHAR(36) NOT NULL,
    expires_at BIGINT NOT NULL,
    used_at BIGINT NULL,
    created_at BIGINT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
    INDEX (user_id),
    INDEX (expires_at)
);
