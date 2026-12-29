import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
  type InfiniteData,
} from "@tanstack/react-query";
import type { CreateWidgetInput, WidgetPage } from "../api/widget-schemas.js";
import { useWidgetsApi } from "../widgets-context.js";

export const widgetKeys = {
  all: ["widgets"] as const,
  list: () => ["widgets", "list"] as const,
  detail: (id: string) => ["widgets", "detail", id] as const,
};

export function useWidgets() {
  const api = useWidgetsApi();
  return useInfiniteQuery({
    queryKey: widgetKeys.list(),
    queryFn: ({ pageParam, signal }) => api.list(pageParam, signal),
    initialPageParam: null as string | null,
    getNextPageParam: (page) => page.nextCursor,
  });
}

export function useWidget(id: string) {
  const api = useWidgetsApi();
  return useQuery({
    queryKey: widgetKeys.detail(id),
    queryFn: ({ signal }) => api.get(id, signal),
  });
}

export function useCreateWidget() {
  const api = useWidgetsApi();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateWidgetInput) => api.create(input),
    // The server creates the identifier, so the list waits for the response.
    onSuccess: async (widget) => {
      queryClient.setQueryData(widgetKeys.detail(widget.id), widget);
      await queryClient.invalidateQueries({ queryKey: widgetKeys.list() });
    },
  });
}

export function useDeleteWidget() {
  const api = useWidgetsApi();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => api.delete(id),
    onMutate: async (id) => {
      await queryClient.cancelQueries({ queryKey: widgetKeys.list() });
      const previous = queryClient.getQueryData<InfiniteData<WidgetPage>>(
        widgetKeys.list(),
      );
      queryClient.setQueryData<InfiniteData<WidgetPage>>(
        widgetKeys.list(),
        (current) => removeWidget(current, id),
      );
      return { previous };
    },
    onError: (_error, _id, context) => {
      if (context?.previous !== undefined) {
        queryClient.setQueryData(widgetKeys.list(), context.previous);
      }
    },
    onSuccess: (_data, id) => {
      queryClient.removeQueries({ queryKey: widgetKeys.detail(id) });
    },
    onSettled: async () => {
      await queryClient.invalidateQueries({ queryKey: widgetKeys.list() });
    },
  });
}

function removeWidget(
  current: InfiniteData<WidgetPage> | undefined,
  id: string,
): InfiniteData<WidgetPage> | undefined {
  if (current === undefined) {
    return undefined;
  }
  return {
    ...current,
    pages: current.pages.map((page) => ({
      ...page,
      items: page.items.filter((widget) => widget.id !== id),
    })),
  };
}
