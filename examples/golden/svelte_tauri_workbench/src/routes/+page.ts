import { voxRoutes } from "$lib/routes.manifest";

export const load = async ({ params, url }: { params: Record<string, string>; url: URL }) => {
  const route = voxRoutes.find((r) => r.path === "/");
  const search = route?.validateSearch ? route.validateSearch(url) : {};
  const data = route?.loader ? await route.loader({ params, search }) : undefined;
  return { data, search, loader: "list_tasks" };
};
