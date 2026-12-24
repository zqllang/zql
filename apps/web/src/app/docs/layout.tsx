import { DocsNav, DocsPager } from "@/components/docs-nav";
import styles from "./docs.module.css";

export default function DocsLayout({ children }: { children: React.ReactNode }) {
  return (
    <div className={`wrap ${styles.docs}`}>
      <DocsNav className={styles.nav} />
      <article className={`enter ${styles.article}`}>
        {children}
        <DocsPager className={styles.pager} />
      </article>
    </div>
  );
}
