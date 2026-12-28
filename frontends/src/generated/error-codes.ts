export const ErrorCode = {

  InternalError: 10000 as const,

  BadRequest: 10001 as const,

  Unauthorized: 10002 as const,

  Forbidden: 10003 as const,

  NotFound: 10004 as const,

  ValidationError: 10005 as const,

  DatabaseError: 10006 as const,

  ConfigReadFailed: 10007 as const,

  ConfigWriteFailed: 10008 as const,

  ConfigValidationFailed: 10009 as const,

  ConfigReloadUnavailable: 10010 as const,

  ConfigTemplateUnavailable: 10011 as const,

  ConfigReloadFailed: 10012 as const,

  MissingRequiredConfig: 10013 as const,

  SetupSecurityViolation: 10014 as const,

  DatabaseConnectionFailed: 10015 as const,

  KvConnectionFailed: 10016 as const,

  MultipartParseFailed: 10017 as const,

  RequestPayloadTooLarge: 10018 as const,

  FileUploadMissing: 10019 as const,

  ImapOperationFailed: 10020 as const,

  EmailParseFailed: 10021 as const,

  EmailMessageNotFound: 10022 as const,

  EmailAccountNotFound: 10023 as const,

  EmailFolderNotFound: 10024 as const,

  EmailAttachmentNotFound: 10025 as const,

  ChatDataAccessFailed: 10026 as const,

  NotifyDataAccessFailed: 10027 as const,

  SessionOperationFailed: 10028 as const,

  UserContextMissing: 10029 as const,

  UserDataAccessFailed: 10030 as const,

  UserOperationFailed: 10031 as const,

  EmailDataAccessFailed: 10032 as const,

  FileManagerDataAccessFailed: 10033 as const,

  SerializationFailed: 10034 as const,

  TokenGenerationFailed: 10035 as const,

  IntegrationServiceUnavailable: 10036 as const,

  FeatureDisabled: 10037 as const,

  UserNotFound: 11000 as const,

  InvalidPassword: 11001 as const,

  UserAlreadyExists: 11002 as const,

  TokenExpired: 11003 as const,

  RegistrationDisabled: 11004 as const,

  CaptchaRequired: 11005 as const,

  InvalidCaptcha: 11006 as const,

  TotpRequired: 11007 as const,

  TotpInvalid: 11008 as const,

  TotpNotEnabled: 11009 as const,

  TotpAlreadyEnabled: 11010 as const,

  ClientPasswordNotFound: 11011 as const,

  ClientPasswordLimitReached: 11012 as const,

  InvalidClientPasswordName: 11013 as const,

  FileNotFound: 12000 as const,

  FileAlreadyExists: 12001 as const,

  FileAccessDenied: 12002 as const,

  FileTooLarge: 12003 as const,

  FileOperationFailed: 12004 as const,

  FileStorageFull: 12005 as const,

  FileQuotaExceeded: 12006 as const,

  FileNameInvalid: 12007 as const,

  FileTypeNotAllowed: 12008 as const,

  FileEncryptionFailed: 12009 as const,

  FileDecryptionFailed: 12010 as const,

  FileVersionNotFound: 12011 as const,

  FileLocked: 12012 as const,

  FilePathTraversal: 12013 as const,

  ShareNotFound: 13000 as const,

  ShareExpired: 13001 as const,

  ShareAccessDenied: 13002 as const,

  WebdavOperationFailed: 14000 as const,

  S3OperationFailed: 15000 as const,

  S3BucketNotFound: 15001 as const,

  FtpOperationFailed: 16000 as const,

  FtpConnectionFailed: 16001 as const,

  SftpOperationFailed: 17000 as const,

  SftpConnectionFailed: 17001 as const,

  NextcloudOperationFailed: 18000 as const,

  PluginOperationFailed: 19000 as const,

  PluginNotFound: 19001 as const,

  PluginAlreadyInstalled: 19002 as const,

  PluginInstallFailed: 19003 as const,

  ExtensionOperationFailed: 20000 as const,

  TaskOperationFailed: 21000 as const,

  BackupOperationFailed: 22000 as const,

  ZeroTierOperationFailed: 24000 as const,
} as const;

export type ErrorCodeType = (typeof ErrorCode)[keyof typeof ErrorCode];


export const ErrorMessages: Record<number, string> = {
  [10000]: "Internal server error",
  [10001]: "Bad request",
  [10002]: "Unauthorized",
  [10003]: "Forbidden",
  [10004]: "Not found",
  [10005]: "Validation error",
  [10006]: "Database error",
  [10007]: "Config read failed",
  [10008]: "Config write failed",
  [10009]: "Config validation failed",
  [10010]: "Config reload unavailable",
  [10011]: "Config template unavailable",
  [10012]: "Config reload failed",
  [10013]: "Missing required config",
  [10014]: "Setup security violation",
  [10015]: "Database connection failed",
  [10016]: "KV connection failed",
  [10017]: "Multipart parse failed",
  [10018]: "Request payload too large",
  [10019]: "File upload missing",
  [10020]: "IMAP operation failed",
  [10021]: "Email parse failed",
  [10022]: "Email message not found",
  [10023]: "Email account not found",
  [10024]: "Email folder not found",
  [10025]: "Email attachment not found",
  [10026]: "Chat data access failed",
  [10027]: "Notify data access failed",
  [10028]: "Session operation failed",
  [10029]: "User context missing",
  [10030]: "User data access failed",
  [10031]: "User operation failed",
  [10032]: "Email data access failed",
  [10033]: "File manager data access failed",
  [10034]: "Serialization failed",
  [10035]: "Token generation failed",
  [10036]: "Integration service unavailable",
  [10037]: "Feature disabled",
  [11000]: "User not found",
  [11001]: "Invalid password",
  [11002]: "User already exists",
  [11003]: "Token expired",
  [11004]: "Registration disabled",
  [11005]: "Captcha required",
  [11006]: "Invalid captcha",
  [11007]: "Authenticator code required",
  [11008]: "Invalid authenticator or backup code",
  [11009]: "Authenticator is not enabled",
  [11010]: "Authenticator is already enabled",
  [11011]: "Client password not found",
  [11012]: "Client password limit reached",
  [11013]: "Invalid client password name",
  [12000]: "File not found",
  [12001]: "File already exists",
  [12002]: "File access denied",
  [12003]: "File too large",
  [12004]: "File operation failed",
  [12005]: "File storage full",
  [12006]: "File quota exceeded",
  [12007]: "File name invalid",
  [12008]: "File type not allowed",
  [12009]: "File encryption failed",
  [12010]: "File decryption failed",
  [12011]: "File version not found",
  [12012]: "File locked",
  [12013]: "File path traversal detected",
  [13000]: "Share not found",
  [13001]: "Share expired",
  [13002]: "Share access denied",
  [14000]: "WebDAV operation failed",
  [15000]: "S3 operation failed",
  [15001]: "S3 bucket not found",
  [16000]: "FTP operation failed",
  [16001]: "FTP connection failed",
  [17000]: "SFTP operation failed",
  [17001]: "SFTP connection failed",
  [18000]: "Nextcloud operation failed",
  [19000]: "Plugin operation failed",
  [19001]: "Plugin not found",
  [19002]: "Plugin already installed",
  [19003]: "Plugin install failed",
  [20000]: "Extension operation failed",
  [21000]: "Task operation failed",
  [22000]: "Backup operation failed",
  [24000]: "ZeroTier operation failed",
};
