import Link from "next/link";

export default function NotFound() {
  return (
    <div className="wrap" style={{ paddingTop: "clamp(64px, 12vw, 160px)" }}>
      <h1 style={{ fontSize: "clamp(40px, 6vw, 80px)" }}>Page not found</h1>
      <p style={{ margin: "20px 0 28px", color: "var(--muted)" }}>
        There is nothing at this address.
      </p>
      <Link className="button" href="/">
        Go to the home page
      </Link>
    </div>
  );
}
