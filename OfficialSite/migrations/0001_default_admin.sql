-- Insert or update default admin with secure password hashing
-- 插入或更新默认管理员（使用安全密码哈希）
-- 
-- Password: admin888
-- Format: FileUni legacy hash (SHA-256 with 'salt-for-FileUni-legacy' suffix)
-- Hash: echo -n 'admin888salt-for-FileUni-legacy' | sha256sum
-- 
-- Note: This is a placeholder. On first login, the system will auto-migrate
-- to use a random salt and secure PBKDF2 hashing.
-- 注意：这是一个占位符。首次登录时，系统将自动迁移到使用随机盐和安全 PBKDF2 哈希。
-- 
-- Legacy hash for backward compatibility (will be migrated on first successful login)
-- 旧版哈希用于向后兼容（将在首次成功登录时迁移）
INSERT INTO users (username, password_hash, role) 
VALUES ('admin', '4ee47fdb1ebe4d45a6b2674a7b1064953c8bfb02335e08f263fd328f2e953f0b', 'admin')
ON CONFLICT(username) DO UPDATE SET role = 'admin';