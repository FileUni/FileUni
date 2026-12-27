-- Add password_salt column for secure password hashing / 添加密码盐字段用于安全密码哈希
ALTER TABLE users ADD COLUMN password_salt TEXT;

-- Add deleted_at column for soft delete / 添加删除时间字段用于软删除
ALTER TABLE users ADD COLUMN deleted_at DATETIME DEFAULT NULL;

-- Add login_attempts column for brute force protection / 添加登录尝试次数字段用于防爆破
ALTER TABLE users ADD COLUMN login_attempts INTEGER DEFAULT 0;

-- Add locked_until column for account lockout / 添加锁定时间字段
ALTER TABLE users ADD COLUMN locked_until DATETIME DEFAULT NULL;

-- Create index for soft delete queries / 为软删除查询创建索引
CREATE INDEX IF NOT EXISTS idx_users_deleted_at ON users(deleted_at);

-- Create index for login rate limiting / 为登录频率限制创建索引
CREATE INDEX IF NOT EXISTS idx_users_locked_until ON users(locked_until);
