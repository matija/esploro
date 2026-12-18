import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useToast } from "../../components/Toast";
import { withSessionRetry } from "../../lib/sessionRetry";
import { tableApi } from "./api";
import type { TableQueryRequest, TableQueryResult } from "./types";

interface PageSnapshot {
  data: TableQueryResult;
  updatedAt: number;
  profileVersion?: string;
}

export function useTablePage(
  connectionId: string | null,
  sessionId: string | undefined,
  profileVersion: string | undefined,
  request: TableQueryRequest,
  showTotalCount: boolean,
  editing: boolean,
) {
  const { toast } = useToast();
  const enabled = !!connectionId && !!sessionId;
  const page = useQuery({
    queryKey: ["table-viewer", sessionId, request],
    queryFn: ({ signal }) => withSessionRetry(connectionId!, (id) => tableApi.queryTableData(id, request, signal), toast),
    enabled: enabled && !editing,
    placeholderData: (data, previous) => previous?.queryKey[1] === sessionId ? data : undefined,
  });
  const { database, schema, table, filters, rawWhere } = request;
  const { data: countData } = useQuery({
    queryKey: ["table-viewer-count", sessionId, database, schema, table, filters, rawWhere],
    queryFn: ({ signal }) => withSessionRetry(connectionId!, (id) => tableApi.queryTableCount(id, {
      ...request, sortColumn: null, sortDirection: null, page: 0,
    }, signal), toast),
    enabled: enabled && showTotalCount,
    staleTime: 60_000,
    placeholderData: (data, previous) => previous?.queryKey[1] === sessionId ? data : undefined,
  });

  const [snapshot, setSnapshot] = useState<PageSnapshot | null>(null);
  if (editing && !snapshot && page.data) {
    setSnapshot({ data: page.data, updatedAt: page.dataUpdatedAt, profileVersion });
  }
  if (!editing && snapshot) setSnapshot(null);

  return {
    data: snapshot?.data ?? page.data,
    dataUpdatedAt: snapshot?.updatedAt ?? page.dataUpdatedAt,
    profileChanged: !!snapshot && snapshot.profileVersion !== profileVersion,
    countData,
    error: snapshot ? null : page.error,
    isLoading: !snapshot && page.isLoading,
    isFetching: page.isFetching,
    refetch: page.refetch,
  };
}
