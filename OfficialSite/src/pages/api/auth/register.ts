export const prerender = false;

import type { APIRoute } from 'astro';
import {
  hashPassword,
  generateSalt,
  checkRegisterRateLimit,
  type Env
} from '../../../lib/auth';


export const POST: APIRoute = async ({ request, locals, clientAddress }) => {
  const env = (locals as any).runtime.env as Env;
  const body = (await request.json()) as { username?: string; password?: string };
  const { username, password } = body;


  const clientIp = clientAddress || 'unknown';


  if (!username || typeof username !== 'string') {
    return new Response(JSON.stringify({ error: "Username is required" }), { status: 400 });
  }

  if (username.length < 3 || username.length > 32) {
    return new Response(JSON.stringify({ error: "Username must be between 3 and 32 characters" }), { status: 400 });
  }


  if (username.includes('@')) {
    return new Response(JSON.stringify({ error: "Username cannot be an email address" }), { status: 400 });
  }


  if (!/^[a-zA-Z0-9_]+$/.test(username)) {
    return new Response(JSON.stringify({ error: "Username can only contain letters, numbers, and underscores" }), { status: 400 });
  }


  if (!password || typeof password !== 'string') {
    return new Response(JSON.stringify({ error: "Password is required" }), { status: 400 });
  }

  if (password.length < 8) {
    return new Response(JSON.stringify({ error: "Password must be at least 8 characters" }), { status: 400 });
  }

  if (password.length > 128) {
    return new Response(JSON.stringify({ error: "Password must be less than 128 characters" }), { status: 400 });
  }


  const hasLower = /[a-z]/.test(password);
  const hasUpper = /[A-Z]/.test(password);
  const hasNumber = /[0-9]/.test(password);
  const strengthCount = [hasLower, hasUpper, hasNumber].filter(Boolean).length;

  if (strengthCount < 2) {
    return new Response(JSON.stringify({
      error: "Password must contain at least 2 of: lowercase letters, uppercase letters, numbers"
    }), { status: 400 });
  }


  const rateCheck = await checkRegisterRateLimit(env.DB, clientIp);
  if (!rateCheck.allowed) {
    return new Response(JSON.stringify({
      error: "Too many registration attempts. Please try again later.",
      retryAfter: rateCheck.retryAfter
    }), { status: 429 });
  }

  try {

    const existing = await env.DB.prepare(
      "SELECT id, deleted_at FROM users WHERE username = ?"
    ).bind(username).first();

    if (existing) {
      if (existing['deleted_at']) {

        return new Response(JSON.stringify({ error: "Username is not available" }), { status: 400 });
      }
      return new Response(JSON.stringify({ error: "Username already exists" }), { status: 400 });
    }


    const salt = generateSalt();
    const hashedPassword = await hashPassword(password, salt);


    await env.DB.prepare(
      "INSERT INTO users (username, password_hash, password_salt, role) VALUES (?, ?, ?, 'user')"
    )
      .bind(username, hashedPassword, salt)
      .run();

    return new Response(JSON.stringify({
      message: "User registered successfully",
      username
    }), { status: 201 });
  } catch (e: any) {
    console.error("Registration error:", e);
    return new Response(JSON.stringify({ error: "An error occurred during registration" }), { status: 500 });
  }
};
